use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde::Deserialize;

/// Per-model pricing: cost per 1 million tokens.
#[derive(Clone, Deserialize)]
pub struct ModelPrice {
    pub input_per_million: f64,
    pub output_per_million: f64,
}

/// Static map of model name -> pricing.
#[derive(Clone)]
pub struct PriceTable {
    prices: HashMap<String, ModelPrice>,
    /// Per-model last warn time. Re-warns once per `MISSING_MODEL_WARN_INTERVAL`.
    warned_missing_models: Arc<Mutex<HashMap<String, Instant>>>,
}

const MISSING_MODEL_WARN_INTERVAL: Duration = Duration::from_secs(300);
const PRICING_PATH_ENV: &str = "HIVEPLANE_PRICING_PATH";
const EMBEDDED_PRICING_ASSET: &str = include_str!("../../pricing/models.json");

const FALLBACK_PRICES: &[(&str, f64, f64)] = &[
    ("gpt-4o", 2.50, 10.00),
    ("gpt-4o-mini", 0.15, 0.60),
    ("gpt-4-turbo", 10.00, 30.00),
    ("gpt-3.5-turbo", 0.50, 1.50),
    ("claude-3-5-sonnet-20241022", 3.00, 15.00),
    ("claude-3-5-haiku-20241022", 0.80, 4.00),
    ("claude-3-opus-20240229", 15.00, 75.00),
    ("gemini-1.5-pro", 1.25, 5.00),
    ("gemini-1.5-flash", 0.075, 0.30),
    ("gemini-2.0-flash", 0.10, 0.40),
    ("llama3", 0.00, 0.00),
    ("llama3.2", 0.00, 0.00),
];

impl PriceTable {
    /// Build the default price table from externalized JSON pricing.
    pub fn default_table() -> Self {
        let prices = match load_price_map() {
            Ok(prices) => prices,
            Err(error) => {
                tracing::warn!(%error, "failed to load pricing asset; using hardcoded fallback");
                fallback_price_map()
            }
        };

        PriceTable {
            prices,
            warned_missing_models: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    /// Calculate the cost in USD for the given model and token counts.
    /// Returns 0.0 for unknown models (including Ollama models with free pricing).
    pub fn cost_usd(&self, model: &str, input_tokens: u64, output_tokens: u64) -> f64 {
        match self.prices.get(model) {
            Some(price) => {
                (input_tokens as f64 / 1_000_000.0) * price.input_per_million
                    + (output_tokens as f64 / 1_000_000.0) * price.output_per_million
            }
            None => {
                self.warn_missing_model_once(model);
                0.0
            }
        }
    }

    pub fn has_model(&self, model: &str) -> bool {
        self.prices.contains_key(model)
    }

    fn warn_missing_model_once(&self, model: &str) {
        let mut warned = self
            .warned_missing_models
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let now = Instant::now();
        let should_warn = match warned.get(model) {
            Some(last) => now.duration_since(*last) >= MISSING_MODEL_WARN_INTERVAL,
            None => true,
        };
        if should_warn {
            warned.insert(model.to_string(), now);
            tracing::warn!(
                model = %model,
                "metering price lookup missing model; defaulting usage cost to $0.00"
            );
        }
    }
}

fn load_price_map() -> Result<HashMap<String, ModelPrice>, String> {
    if let Some(path) = std::env::var_os(PRICING_PATH_ENV) {
        let path = std::path::PathBuf::from(path);
        let data = std::fs::read_to_string(&path)
            .map_err(|err| format!("failed to read {}: {err}", path.display()))?;
        return parse_price_map(&data).map_err(|err| {
            format!(
                "failed to parse pricing JSON from {}: {err}",
                path.display()
            )
        });
    }

    parse_price_map(EMBEDDED_PRICING_ASSET)
        .map_err(|err| format!("failed to parse embedded pricing JSON: {err}"))
}

fn parse_price_map(raw: &str) -> Result<HashMap<String, ModelPrice>, serde_json::Error> {
    serde_json::from_str(raw)
}

fn fallback_price_map() -> HashMap<String, ModelPrice> {
    FALLBACK_PRICES
        .iter()
        .map(|(model, input_per_million, output_per_million)| {
            (
                (*model).to_string(),
                ModelPrice {
                    input_per_million: *input_per_million,
                    output_per_million: *output_per_million,
                },
            )
        })
        .collect()
}
