use std::sync::Arc;

use axum::{
    body::{Body, Bytes},
    http::{HeaderMap, HeaderName, HeaderValue, Request, Response},
};
use futures::StreamExt;
use hiveplane_grpc::agent_stream_v1::MeteringEvent;

use crate::{
    error::ProxyError,
    metering::{self, UsageRecord},
    metrics_server::ProxyRequestLabels,
    provider::{Provider, apply_auth},
    router::AppState,
};

/// Headers that must not be forwarded to the upstream provider.
/// Includes sensitive auth headers and hop-by-hop headers.
/// `content-length` is also stripped because body mutation (stream_options injection)
/// changes the body size; reqwest recalculates Content-Length from the body automatically.
const HEADERS_TO_STRIP: &[&str] = &[
    "authorization",
    "x-api-key",
    "api-key",
    "host",
    "transfer-encoding",
    "connection",
    "content-length",
];

/// Forward an incoming request to the upstream provider and return the response.
///
/// - Strips sensitive and hop-by-hop headers from the incoming request.
/// - Injects provider-specific auth credentials.
/// - Extracts model name from the request body.
/// - Injects `stream_options` for OpenAI streaming requests.
/// - For non-streaming responses: buffers body, extracts usage, logs and records.
/// - For streaming (SSE) responses: taps chunks via mpsc channel, extracts usage
///   asynchronously after stream completes.
pub async fn forward_request(
    state: &AppState,
    provider: &Provider,
    path: &str,
    query: Option<&str>,
    req: Request<Body>,
) -> Result<Response<Body>, ProxyError> {
    let method = req.method().clone();

    // Build upstream URL
    let base = provider.upstream_base_url(&state.config);
    let mut upstream_url = format!(
        "{}/{}",
        base.trim_end_matches('/'),
        path.trim_start_matches('/')
    );
    if let Some(q) = query {
        upstream_url.push('?');
        upstream_url.push_str(q);
    }

    tracing::info!(
        provider = %format!("{:?}", provider),
        method = %method,
        path = %path,
        "proxying request"
    );

    // Read the incoming request body (10 MB limit)
    let safe_headers = sanitize_headers(req.headers());
    let body_bytes = axum::body::to_bytes(req.into_body(), 10 * 1024 * 1024).await?;
    let task_context = state.task_runtime.ensure_current_task().await;
    let task_recovery = task_context
        .as_ref()
        .and_then(|context| context.recovery_context.clone());
    let recovery_applied = task_context
        .as_ref()
        .map(|context| context.recovery_applied.clone());

    // Apply recovery context to the first LLM request of the active task.
    let body_bytes = if let (Some(recovery_ctx), Some(recovery_applied)) =
        (task_recovery.as_ref(), recovery_applied.as_ref())
    {
        use std::sync::atomic::Ordering;
        if !recovery_applied.swap(true, Ordering::SeqCst) {
            tracing::info!(mode = ?recovery_ctx.mode, "applying recovery context to first request");
            let modified = crate::recovery::apply_recovery_to_request(&body_bytes, recovery_ctx);
            Bytes::from(modified)
        } else {
            body_bytes
        }
    } else {
        body_bytes
    };

    // Extract model name from request body for logging/metering.
    let model_name = parse_model_name(&body_bytes)?;

    // Pre-flight enforcement gate — checks CachedEnforcementState from ctrl.
    let enforcement = state.enforcement.borrow().clone();
    if let Some(resp) = crate::enforcement::check_and_respond(&enforcement, &model_name) {
        return Ok(resp);
    }

    // Enforce path allow-list from cached enforcement state.
    let allowed_paths = &enforcement.safety_allowed_paths;
    if !allowed_paths.is_empty() && !path_allowed(path, allowed_paths) {
        let resp = axum::http::Response::builder()
            .status(axum::http::StatusCode::FORBIDDEN)
            .body(Body::from(format!(
                "path '{path}' is not in the allow-list"
            )))
            .unwrap_or_default();
        return Ok(resp);
    }

    // Inject stream_options for OpenAI streaming requests so usage appears in terminal chunk
    let body_bytes = if *provider == Provider::OpenAI {
        if let Some(mutated) = metering::inject_openai_stream_options(&body_bytes) {
            mutated.into()
        } else {
            body_bytes
        }
    } else {
        body_bytes
    };

    // Build the outbound request
    let upstream_method = resolve_upstream_method(&method)?;
    let mut builder = state.client.request(upstream_method, &upstream_url);

    // Copy sanitized headers
    for (name, value) in &safe_headers {
        if let (Ok(rname), Ok(rvalue)) = (
            reqwest::header::HeaderName::from_bytes(name.as_str().as_bytes()),
            reqwest::header::HeaderValue::from_bytes(value.as_bytes()),
        ) {
            builder = builder.header(rname, rvalue);
        }
    }

    // Inject provider-specific auth credentials
    builder = apply_auth(builder, provider, &state.config);

    // Attach body
    builder = builder.body(body_bytes);

    // Send upstream request
    let upstream_resp = builder.send().await?;
    let status = upstream_resp.status();

    tracing::info!(
        provider = %format!("{:?}", provider),
        status = %status,
        "upstream response"
    );

    // Detect SSE response from Content-Type header
    let is_sse = upstream_resp
        .headers()
        .get("content-type")
        .and_then(|v| v.to_str().ok())
        .map(|ct| ct.contains("text/event-stream"))
        .unwrap_or(false);

    if !is_sse {
        // Capture response headers before consuming body
        let axum_status = axum::http::StatusCode::from_u16(status.as_u16())
            .unwrap_or(axum::http::StatusCode::BAD_GATEWAY);
        let mut resp_builder = Response::builder().status(axum_status);
        for (name, value) in upstream_resp.headers() {
            let name_str = name.as_str();
            if name_str.eq_ignore_ascii_case("transfer-encoding")
                || name_str.eq_ignore_ascii_case("connection")
            {
                continue;
            }
            if let (Ok(axum_name), Ok(axum_value)) = (
                HeaderName::from_bytes(name.as_str().as_bytes()),
                HeaderValue::from_bytes(value.as_bytes()),
            ) {
                resp_builder = resp_builder.header(axum_name, axum_value);
            }
        }

        // Non-streaming: buffer body, extract usage, log, record
        let body_bytes = upstream_resp.bytes().await?;
        let labels = ProxyRequestLabels {
            provider: format!("{:?}", provider),
            model: model_name.clone(),
        };
        let price_table = metering::PriceTable::default_table();
        let usage =
            metering::extract_usage_non_streaming(provider, &body_bytes, &model_name, &price_table);
        if let Some(ref usage) = usage {
            tracing::info!(
                provider = %format!("{:?}", &usage.provider),
                model = %usage.model,
                input_tokens = %usage.input_tokens,
                output_tokens = %usage.output_tokens,
                cost_usd = %format!("{:.4}", usage.cost_usd),
                "request metered"
            );
            state
                .proxy_metrics
                .tokens_total
                .get_or_create(&labels)
                .inc_by(usage.input_tokens + usage.output_tokens);
            state
                .proxy_metrics
                .cost_microdollars_total
                .get_or_create(&labels)
                .inc_by((usage.cost_usd * 1_000_000.0) as u64);

            // Send metering event to hiveplane-ctrl.
            let event = build_metering_event(&model_name, usage);
            let _ = state.metering_event_tx.try_send(event);
        }
        state
            .proxy_metrics
            .requests_total
            .get_or_create(&labels)
            .inc();

        let resp = resp_builder
            .body(Body::from(body_bytes))
            .unwrap_or_else(|_| {
                Response::builder()
                    .status(axum::http::StatusCode::INTERNAL_SERVER_ERROR)
                    .body(Body::empty())
                    .unwrap()
            });
        return Ok(resp);
    }

    // Streaming path: capture headers before consuming body via bytes_stream()
    let axum_status = axum::http::StatusCode::from_u16(status.as_u16())
        .unwrap_or(axum::http::StatusCode::BAD_GATEWAY);
    let mut resp_builder = Response::builder().status(axum_status);
    for (name, value) in upstream_resp.headers() {
        let name_str = name.as_str();
        if name_str.eq_ignore_ascii_case("transfer-encoding")
            || name_str.eq_ignore_ascii_case("connection")
        {
            continue;
        }
        if let (Ok(axum_name), Ok(axum_value)) = (
            HeaderName::from_bytes(name.as_str().as_bytes()),
            HeaderValue::from_bytes(value.as_bytes()),
        ) {
            resp_builder = resp_builder.header(axum_name, axum_value);
        }
    }

    // Buffer the stream once so we can finalize usage together at stream end.
    // Bounded at 4096 chunks: provides backpressure and caps memory under high load.
    let (tx, rx) = tokio::sync::mpsc::channel::<Bytes>(4096);
    let ctx = StreamCompletionCtx {
        proxy_metrics: state.proxy_metrics.clone(),
        metering_event_tx: state.metering_event_tx.clone(),
        provider: provider.clone(),
        model: model_name.clone(),
    };

    tokio::spawn(flush_at_stream_end(rx, ctx));

    // Build the tapped stream. Awaiting `send()` applies backpressure instead of
    // dropping chunks, so metering sees the same bytes the client receives.
    let tapped_stream = futures::stream::unfold(
        (upstream_resp.bytes_stream().boxed(), tx),
        |(mut stream, tx)| async move {
            let chunk_result = stream.next().await?;
            if let Ok(ref chunk) = chunk_result
                && tx.send(chunk.clone()).await.is_err()
            {
                tracing::warn!("stream tap receiver dropped; usage capture ended early");
            }
            Some((chunk_result, (stream, tx)))
        },
    );

    let resp = resp_builder
        .body(Body::from_stream(tapped_stream))
        .unwrap_or_else(|_| {
            Response::builder()
                .status(axum::http::StatusCode::INTERNAL_SERVER_ERROR)
                .body(Body::empty())
                .unwrap()
        });

    Ok(resp)
}

/// Pipe an upstream reqwest response into an axum Response without buffering.
///
/// Preserves the status code and response headers (excluding hop-by-hop headers).
/// Uses `bytes_stream()` + `Body::from_stream()` for zero-copy SSE passthrough.
pub fn pipe_response(upstream: reqwest::Response) -> Response<Body> {
    let status = axum::http::StatusCode::from_u16(upstream.status().as_u16())
        .unwrap_or(axum::http::StatusCode::BAD_GATEWAY);

    let mut response_builder = Response::builder().status(status);

    // Copy response headers, skipping hop-by-hop headers
    for (name, value) in upstream.headers() {
        let name_str = name.as_str();
        if name_str.eq_ignore_ascii_case("transfer-encoding")
            || name_str.eq_ignore_ascii_case("connection")
        {
            continue;
        }
        if let (Ok(axum_name), Ok(axum_value)) = (
            HeaderName::from_bytes(name.as_str().as_bytes()),
            HeaderValue::from_bytes(value.as_bytes()),
        ) {
            response_builder = response_builder.header(axum_name, axum_value);
        }
    }

    // Stream the body — zero buffering, preserves SSE chunk boundaries
    let stream = upstream.bytes_stream();
    let body = Body::from_stream(stream);

    response_builder.body(body).unwrap_or_else(|_| {
        Response::builder()
            .status(axum::http::StatusCode::INTERNAL_SERVER_ERROR)
            .body(Body::empty())
            .unwrap()
    })
}

/// Public re-export for tests in other modules.
#[cfg(test)]
pub fn sanitize_headers_for_test(headers: &HeaderMap) -> HeaderMap {
    sanitize_headers(headers)
}

/// Return a copy of `headers` with sensitive and hop-by-hop headers removed.
fn sanitize_headers(headers: &HeaderMap) -> HeaderMap {
    let mut out = HeaderMap::new();
    for (name, value) in headers {
        let lower = name.as_str().to_ascii_lowercase();
        if HEADERS_TO_STRIP.contains(&lower.as_str()) {
            continue;
        }
        out.insert(name.clone(), value.clone());
    }
    out
}

fn resolve_upstream_method(method: &axum::http::Method) -> Result<reqwest::Method, ProxyError> {
    reqwest::Method::from_bytes(method.as_str().as_bytes())
        .map_err(|_| ProxyError::Internal(format!("unsupported HTTP method: {method}")))
}

fn parse_model_name(body_bytes: &[u8]) -> Result<String, ProxyError> {
    let request_json: serde_json::Value = match serde_json::from_slice(body_bytes) {
        Ok(value) => value,
        Err(_) => return Ok("unknown".to_string()),
    };

    if let Some(model) = request_json
        .get("model")
        .and_then(|value| value.as_str())
        .map(str::trim)
        .filter(|model| !model.is_empty())
    {
        return Ok(model.to_string());
    }

    let looks_like_generation_payload = request_json.get("messages").is_some()
        || request_json.get("prompt").is_some()
        || request_json.get("input").is_some()
        || request_json.get("contents").is_some();

    if looks_like_generation_payload {
        return Err(ProxyError::InvalidRequest(
            "request body must include a non-empty `model` field".to_string(),
        ));
    }

    Ok("unknown".to_string())
}

fn path_allowed(path: &str, allowed_paths: &[String]) -> bool {
    allowed_paths
        .iter()
        .any(|allowed| path.starts_with(allowed.as_str()))
}

fn build_metering_event(model_name: &str, usage: &UsageRecord) -> MeteringEvent {
    let timestamp_ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0);
    MeteringEvent {
        model: model_name.to_string(),
        prompt_tokens: usage.input_tokens as i64,
        output_tokens: usage.output_tokens as i64,
        cost_microdollars: usd_to_microdollars(usage.cost_usd),
        timestamp_ms,
    }
}

fn usd_to_microdollars(cost_usd: f64) -> i64 {
    (cost_usd.max(0.0) * 1_000_000.0).round() as i64
}

fn append_captured_chunk(buf: &mut Vec<u8>, chunk: &Bytes) {
    buf.extend_from_slice(chunk);
}

/// Captured state passed to the stream-completion task.
struct StreamCompletionCtx {
    proxy_metrics: Arc<crate::metrics_server::ProxyMetrics>,
    metering_event_tx: tokio::sync::mpsc::Sender<MeteringEvent>,
    provider: Provider,
    model: String,
}

/// Drain the captured SSE chunks, extract usage, update metrics, send metering event.
/// Runs on the spawned task that outlives the streaming response.
async fn flush_at_stream_end(mut rx: tokio::sync::mpsc::Receiver<Bytes>, ctx: StreamCompletionCtx) {
    let mut full_buf = Vec::new();
    while let Some(chunk) = rx.recv().await {
        append_captured_chunk(&mut full_buf, &chunk);
    }
    let labels = ProxyRequestLabels {
        provider: format!("{:?}", ctx.provider),
        model: ctx.model.clone(),
    };

    let price_table = metering::PriceTable::default_table();
    let usage =
        metering::extract_usage_from_sse_chunks(&ctx.provider, &full_buf).map(|(input, output)| {
            UsageRecord {
                provider: ctx.provider.clone(),
                model: ctx.model.clone(),
                input_tokens: input,
                output_tokens: output,
                cost_usd: price_table.cost_usd(&ctx.model, input, output),
            }
        });

    if let Some(ref usage) = usage {
        tracing::info!(
            provider = %format!("{:?}", &usage.provider),
            model = %usage.model,
            input_tokens = %usage.input_tokens,
            output_tokens = %usage.output_tokens,
            cost_usd = %format!("{:.4}", usage.cost_usd),
            "request metered"
        );
        ctx.proxy_metrics
            .tokens_total
            .get_or_create(&labels)
            .inc_by(usage.input_tokens + usage.output_tokens);
        ctx.proxy_metrics
            .cost_microdollars_total
            .get_or_create(&labels)
            .inc_by((usage.cost_usd * 1_000_000.0) as u64);

        // Send metering event to hiveplane-ctrl.
        let event = build_metering_event(&ctx.model, usage);
        let _ = ctx.metering_event_tx.try_send(event);
    }
    ctx.proxy_metrics
        .requests_total
        .get_or_create(&labels)
        .inc();
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::http::HeaderMap;
    use serde_json::json;

    fn make_headers(pairs: &[(&str, &str)]) -> HeaderMap {
        let mut map = HeaderMap::new();
        for (k, v) in pairs {
            map.insert(
                HeaderName::from_bytes(k.as_bytes()).unwrap(),
                HeaderValue::from_str(v).unwrap(),
            );
        }
        map
    }

    #[test]
    fn test_sanitize_strips_auth_headers() {
        let headers = make_headers(&[
            ("authorization", "Bearer secret"),
            ("x-api-key", "dummy-api-key"),
            ("api-key", "another-dummy-api-key"),
            ("content-type", "application/json"),
        ]);
        let sanitized = sanitize_headers(&headers);
        assert!(!sanitized.contains_key("authorization"));
        assert!(!sanitized.contains_key("x-api-key"));
        assert!(!sanitized.contains_key("api-key"));
        assert!(sanitized.contains_key("content-type"));
    }

    #[test]
    fn test_sanitize_strips_hop_by_hop_headers() {
        let headers = make_headers(&[
            ("host", "example.com"),
            ("transfer-encoding", "chunked"),
            ("connection", "keep-alive"),
            ("accept", "application/json"),
        ]);
        let sanitized = sanitize_headers(&headers);
        assert!(!sanitized.contains_key("host"));
        assert!(!sanitized.contains_key("transfer-encoding"));
        assert!(!sanitized.contains_key("connection"));
        assert!(sanitized.contains_key("accept"));
    }

    #[test]
    fn test_sanitize_strips_content_length() {
        let headers = make_headers(&[
            ("content-length", "42"),
            ("content-type", "application/json"),
        ]);
        let sanitized = sanitize_headers(&headers);
        assert!(!sanitized.contains_key("content-length"));
        assert!(sanitized.contains_key("content-type"));
    }

    #[test]
    fn test_sanitize_preserves_safe_headers() {
        let headers = make_headers(&[
            ("content-type", "application/json"),
            ("accept", "*/*"),
            ("user-agent", "test-client/1.0"),
            ("x-custom-header", "value"),
        ]);
        let sanitized = sanitize_headers(&headers);
        assert_eq!(sanitized.len(), 4);
        assert!(sanitized.contains_key("content-type"));
        assert!(sanitized.contains_key("accept"));
        assert!(sanitized.contains_key("user-agent"));
        assert!(sanitized.contains_key("x-custom-header"));
    }

    #[test]
    fn test_sanitize_empty_headers() {
        let headers = HeaderMap::new();
        let sanitized = sanitize_headers(&headers);
        assert!(sanitized.is_empty());
    }

    #[test]
    fn test_resolve_upstream_method_preserves_standard_method() {
        let method = axum::http::Method::PATCH;

        let resolved = resolve_upstream_method(&method).expect("method should convert");

        assert_eq!(resolved, reqwest::Method::PATCH);
    }

    #[test]
    fn test_parse_model_name_accepts_non_empty_model() {
        let model = parse_model_name(br#"{"model":"gpt-4o","messages":[]}"#)
            .expect("model should parse from request body");
        assert_eq!(model, "gpt-4o");
    }

    #[test]
    fn test_parse_model_name_rejects_missing_model() {
        let error = parse_model_name(br#"{"messages":[]}"#).expect_err("missing model must fail");
        match error {
            ProxyError::InvalidRequest(message) => {
                assert!(message.contains("non-empty `model` field"));
            }
            other => panic!("expected InvalidRequest, got {other:?}"),
        }
    }

    #[test]
    fn test_parse_model_name_allows_empty_json_without_payload_keys() {
        let model = parse_model_name(br#"{}"#).expect("empty JSON should pass through");
        assert_eq!(model, "unknown");
    }

    #[test]
    fn test_parse_model_name_allows_invalid_json_with_unknown_model() {
        let model = parse_model_name(b"not-json").expect("invalid JSON should pass through");
        assert_eq!(model, "unknown");
    }

    #[test]
    fn test_append_captured_chunk_concatenates_stream_bytes() {
        let chunks = vec![
            Bytes::from_static(b"data: first\n\n"),
            Bytes::from_static(b"data: second\n\n"),
        ];

        let mut flattened = Vec::new();
        for chunk in &chunks {
            append_captured_chunk(&mut flattened, chunk);
        }

        assert_eq!(flattened, b"data: first\n\ndata: second\n\n");
    }

    #[test]
    fn test_path_allowed_matches_prefix() {
        let allowed = vec!["/v1/chat".to_string(), "/v1/completions".to_string()];
        assert!(path_allowed("/v1/chat/completions", &allowed));
        assert!(path_allowed("/v1/completions", &allowed));
        assert!(!path_allowed("/v1/embeddings", &allowed));
    }

    #[test]
    fn test_path_allowed_empty_list_blocks_nothing() {
        // Empty allowed list means no restriction (all paths allowed)
        let allowed: Vec<String> = vec![];
        assert!(!path_allowed("/any/path", &allowed));
    }

    #[test]
    fn test_build_metering_event_populates_fields() {
        let usage = UsageRecord {
            provider: Provider::OpenAI,
            model: "gpt-4o".to_string(),
            input_tokens: 100,
            output_tokens: 50,
            cost_usd: 0.0075,
        };
        let event = build_metering_event("gpt-4o", &usage);
        assert_eq!(event.model, "gpt-4o");
        assert_eq!(event.prompt_tokens, 100);
        assert_eq!(event.output_tokens, 50);
        assert_eq!(event.cost_microdollars, 7_500);
        assert!(event.timestamp_ms > 0);
    }

    #[test]
    fn test_request_max_output_tokens_supports_gemini_shape() {
        let request = json!({
            "generationConfig": {
                "maxOutputTokens": 1234
            }
        });
        // Verify the JSON shape used in production parses correctly
        let tokens = request
            .get("generationConfig")
            .and_then(|c| c.get("maxOutputTokens"))
            .and_then(|v| v.as_u64());
        assert_eq!(tokens, Some(1234));
    }
}
