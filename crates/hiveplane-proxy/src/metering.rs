use crate::provider::Provider;

mod extract;
mod pricing;

pub use extract::{
    extract_anthropic_usage, extract_gemini_usage, extract_ollama_usage, extract_openai_usage,
    extract_usage_from_sse_chunks, extract_usage_non_streaming, inject_openai_stream_options,
};
pub use pricing::{ModelPrice, PriceTable};

/// Token usage and cost for a single LLM request.
pub struct UsageRecord {
    pub provider: Provider,
    pub model: String,
    pub input_tokens: u64,
    pub output_tokens: u64,
    pub cost_usd: f64,
}

#[cfg(test)]
mod tests {
    use super::*;

    // === extract_openai_usage ===

    #[test]
    fn test_extract_openai_usage_parses_tokens() {
        let body = br#"{"usage":{"prompt_tokens":42,"completion_tokens":137,"total_tokens":179}}"#;
        assert_eq!(extract_openai_usage(body), Some((42, 137)));
    }

    #[test]
    fn test_extract_openai_usage_returns_none_for_missing_usage() {
        let body = br#"{"choices":[]}"#;
        assert_eq!(extract_openai_usage(body), None);
    }

    #[test]
    fn test_extract_openai_usage_returns_none_for_malformed_json() {
        let body = b"not json";
        assert_eq!(extract_openai_usage(body), None);
    }

    // === extract_anthropic_usage ===

    #[test]
    fn test_extract_anthropic_usage_parses_tokens() {
        let body = br#"{"usage":{"input_tokens":42,"output_tokens":137}}"#;
        assert_eq!(extract_anthropic_usage(body), Some((42, 137)));
    }

    #[test]
    fn test_extract_anthropic_usage_returns_none_for_missing_usage() {
        let body = br#"{"content":[]}"#;
        assert_eq!(extract_anthropic_usage(body), None);
    }

    // === extract_gemini_usage ===

    #[test]
    fn test_extract_gemini_usage_parses_tokens() {
        let body = br#"{"usageMetadata":{"promptTokenCount":42,"candidatesTokenCount":137,"totalTokenCount":179}}"#;
        assert_eq!(extract_gemini_usage(body), Some((42, 137)));
    }

    #[test]
    fn test_extract_gemini_usage_returns_none_for_missing_metadata() {
        let body = br#"{"candidates":[]}"#;
        assert_eq!(extract_gemini_usage(body), None);
    }

    // === extract_ollama_usage ===

    #[test]
    fn test_extract_ollama_usage_parses_done_line() {
        let body = b"{\"model\":\"llama3\",\"done\":false,\"response\":\"hello\"}\n{\"model\":\"llama3\",\"done\":true,\"prompt_eval_count\":42,\"eval_count\":137}";
        assert_eq!(extract_ollama_usage(body), Some((42, 137)));
    }

    #[test]
    fn test_extract_ollama_usage_ignores_intermediate_lines() {
        let body = b"{\"done\":false,\"prompt_eval_count\":99,\"eval_count\":99}\n{\"done\":true,\"prompt_eval_count\":42,\"eval_count\":137}";
        assert_eq!(extract_ollama_usage(body), Some((42, 137)));
    }

    #[test]
    fn test_extract_ollama_usage_returns_none_if_no_done_line() {
        let body = b"{\"done\":false,\"prompt_eval_count\":42,\"eval_count\":137}";
        assert_eq!(extract_ollama_usage(body), None);
    }

    // === extract_usage_from_sse_chunks - OpenAI ===

    #[test]
    fn test_extract_openai_sse_parses_terminal_chunk() {
        let chunks = b"data: {\"choices\":[{\"delta\":{\"content\":\"hi\"}}]}\n\ndata: {\"choices\":[{\"delta\":{},\"finish_reason\":\"stop\"}],\"usage\":{\"prompt_tokens\":42,\"completion_tokens\":137}}\n\ndata: [DONE]\n";
        assert_eq!(
            extract_usage_from_sse_chunks(&Provider::OpenAI, chunks),
            Some((42, 137))
        );
    }

    #[test]
    fn test_extract_openai_sse_returns_none_when_no_usage() {
        let chunks = b"data: {\"choices\":[{\"delta\":{\"content\":\"hi\"}}]}\n\ndata: [DONE]\n";
        assert_eq!(
            extract_usage_from_sse_chunks(&Provider::OpenAI, chunks),
            None
        );
    }

    // === extract_usage_from_sse_chunks - Anthropic ===

    #[test]
    fn test_extract_anthropic_sse_captures_input_and_output_tokens() {
        let chunks = b"data: {\"type\":\"message_start\",\"message\":{\"usage\":{\"input_tokens\":42,\"output_tokens\":0}}}\n\ndata: {\"type\":\"content_block_delta\",\"delta\":{\"text\":\"hi\"}}\n\ndata: {\"type\":\"message_delta\",\"delta\":{\"stop_reason\":\"end_turn\"},\"usage\":{\"output_tokens\":137}}\n\ndata: {\"type\":\"message_stop\"}\n";
        assert_eq!(
            extract_usage_from_sse_chunks(&Provider::Anthropic, chunks),
            Some((42, 137))
        );
    }

    #[test]
    fn test_extract_anthropic_sse_returns_none_when_missing_events() {
        // Only message_delta, no message_start -> input_tokens missing
        let chunks = b"data: {\"type\":\"message_delta\",\"usage\":{\"output_tokens\":137}}\n";
        assert_eq!(
            extract_usage_from_sse_chunks(&Provider::Anthropic, chunks),
            None
        );
    }

    // === extract_usage_from_sse_chunks - Gemini ===

    #[test]
    fn test_extract_gemini_sse_parses_usage_metadata() {
        let chunks = b"data: {\"candidates\":[{\"content\":{\"parts\":[{\"text\":\"hi\"}]}}]}\n\ndata: {\"candidates\":[{\"content\":{\"parts\":[{\"text\":\"!\"}]}}],\"usageMetadata\":{\"promptTokenCount\":42,\"candidatesTokenCount\":137}}\n";
        assert_eq!(
            extract_usage_from_sse_chunks(&Provider::Gemini, chunks),
            Some((42, 137))
        );
    }

    // === extract_usage_from_sse_chunks - Ollama ===

    #[test]
    fn test_extract_ollama_sse_delegates_to_ndjson_parser() {
        let chunks = b"{\"done\":false,\"response\":\"hi\"}\n{\"done\":true,\"prompt_eval_count\":42,\"eval_count\":137}";
        assert_eq!(
            extract_usage_from_sse_chunks(&Provider::Ollama, chunks),
            Some((42, 137))
        );
    }

    // === PriceTable::cost_usd ===

    #[test]
    fn test_cost_usd_gpt4o_known_model() {
        let table = PriceTable::default_table();
        // gpt-4o: input=$2.50/1M, output=$10.00/1M
        // 1000 input + 500 output = (1000/1M * 2.50) + (500/1M * 10.00)
        // = 0.0025 + 0.005 = 0.0075
        let cost = table.cost_usd("gpt-4o", 1000, 500);
        assert!(
            (cost - 0.0075).abs() < 1e-10,
            "Expected 0.0075, got {}",
            cost
        );
    }

    #[test]
    fn test_cost_usd_unknown_model_returns_zero() {
        let table = PriceTable::default_table();
        let cost = table.cost_usd("unknown-model-xyz", 1_000_000, 1_000_000);
        assert_eq!(cost, 0.0);
    }

    #[test]
    fn test_cost_usd_ollama_llama3_returns_zero() {
        let table = PriceTable::default_table();
        let cost = table.cost_usd("llama3", 100_000, 50_000);
        assert_eq!(cost, 0.0);
    }

    // === extract_usage_non_streaming ===

    #[test]
    fn test_extract_usage_non_streaming_openai_returns_usage_record() {
        let table = PriceTable::default_table();
        let body = br#"{"usage":{"prompt_tokens":1000,"completion_tokens":500}}"#;
        let record = extract_usage_non_streaming(&Provider::OpenAI, body, "gpt-4o", &table)
            .expect("should extract usage");
        assert_eq!(record.provider, Provider::OpenAI);
        assert_eq!(record.model, "gpt-4o");
        assert_eq!(record.input_tokens, 1000);
        assert_eq!(record.output_tokens, 500);
        assert!((record.cost_usd - 0.0075).abs() < 1e-10);
    }

    #[test]
    fn test_extract_usage_non_streaming_returns_none_on_missing_usage() {
        let table = PriceTable::default_table();
        let body = br#"{"choices":[]}"#;
        let record = extract_usage_non_streaming(&Provider::OpenAI, body, "gpt-4o", &table);
        assert!(record.is_none());
    }

    // === inject_openai_stream_options ===

    #[test]
    fn test_inject_stream_options_adds_field_when_stream_true() {
        let body = br#"{"model":"gpt-4o","stream":true,"messages":[]}"#;
        let result = inject_openai_stream_options(body).expect("should inject");
        let val: serde_json::Value = serde_json::from_slice(&result).unwrap();
        assert_eq!(
            val["stream_options"]["include_usage"],
            serde_json::json!(true)
        );
        assert_eq!(val["stream"], serde_json::json!(true));
    }

    #[test]
    fn test_inject_stream_options_returns_none_when_stream_false() {
        let body = br#"{"model":"gpt-4o","stream":false,"messages":[]}"#;
        assert!(inject_openai_stream_options(body).is_none());
    }

    #[test]
    fn test_inject_stream_options_returns_none_when_stream_missing() {
        let body = br#"{"model":"gpt-4o","messages":[]}"#;
        assert!(inject_openai_stream_options(body).is_none());
    }

    #[test]
    fn test_inject_stream_options_returns_none_for_invalid_json() {
        let body = b"not json";
        assert!(inject_openai_stream_options(body).is_none());
    }
}
