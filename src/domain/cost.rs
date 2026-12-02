//! Price table and the estimate of wasted spend.

use serde::{Deserialize, Serialize};

use super::request::Provider;

/// Prices in USD per million tokens for one model.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ModelPrice {
    /// Model id, or the prefix of dated ids (`claude-haiku-4-5` matches `claude-haiku-4-5-20251001`).
    pub id: String,
    pub input: f64,
    /// Price of writing a token to cache (5-minute cache).
    pub cache_write: f64,
    pub cache_read: f64,
    pub output: f64,
    /// Shortest prompt prefix, in tokens, the provider caches for this model. Shorter
    /// prefixes are never cached, so a change inside them loses nothing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min_cache_tokens: Option<u64>,
}

/// A dated, versioned price table.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PriceTable {
    /// Date the prices were read, `YYYY-MM-DD`.
    pub version: String,
    /// Where the prices were read.
    pub source: String,
    pub models: Vec<ModelPrice>,
}

impl PriceTable {
    /// Minimum cacheable prefix for `model` in tokens; 0 when unknown or unpriced.
    pub fn min_cache_tokens(&self, model: &str) -> u64 {
        self.lookup(model)
            .and_then(|p| p.min_cache_tokens)
            .unwrap_or(0)
    }

    /// Exact id, or the longest id that prefixes `model` followed by `-`.
    pub fn lookup(&self, model: &str) -> Option<&ModelPrice> {
        self.models
            .iter()
            .filter(|p| {
                model == p.id || (model.starts_with(&p.id) && model[p.id.len()..].starts_with('-'))
            })
            .max_by_key(|p| p.id.len())
    }
}

/// Tokens estimated from bytes: four bytes per token, rounded up.
pub fn estimate_tokens(bytes: usize) -> u64 {
    bytes.div_ceil(4) as u64
}

/// Extra spend caused by sending `tokens` uncached instead of reading them from cache,
/// rounded to a millionth of a dollar. With explicit caching a miss writes the cache
/// again, so a miss costs the write price.
pub fn wasted_usd(price: &ModelPrice, provider: Provider, tokens: u64) -> f64 {
    let miss = match provider {
        Provider::Anthropic => price.cache_write,
        Provider::Openai => price.input,
    };
    let usd = tokens as f64 / 1_000_000.0 * (miss - price.cache_read);
    (usd * 1e6).round() / 1e6
}

#[cfg(test)]
mod tests {
    use super::*;

    fn table() -> PriceTable {
        let p = |id: &str, input: f64| ModelPrice {
            id: id.to_string(),
            input,
            cache_write: input * 1.25,
            cache_read: input / 10.0,
            output: input * 5.0,
            min_cache_tokens: None,
        };
        PriceTable {
            version: "2026-12-01".into(),
            source: "test".into(),
            models: vec![p("claude-opus-5", 5.0), p("claude-opus-5-5", 4.0)],
        }
    }

    #[test]
    fn lookup_prefers_longest_prefix() {
        let t = table();
        assert_eq!(t.lookup("claude-opus-5-5").map(|p| p.input), Some(4.0));
        assert_eq!(
            t.lookup("claude-opus-5-20260101").map(|p| p.input),
            Some(5.0)
        );
        assert!(t.lookup("claude-opus-50").is_none());
        assert!(t.lookup("gpt-x").is_none());
    }

    #[test]
    fn waste_uses_write_price_for_explicit_caching() {
        let t = table();
        let p = t.lookup("claude-opus-5").expect("priced");
        let explicit = wasted_usd(p, Provider::Anthropic, 1_000_000);
        let automatic = wasted_usd(p, Provider::Openai, 1_000_000);
        assert!((explicit - 5.75).abs() < 1e-9);
        assert!((automatic - 4.5).abs() < 1e-9);
        assert_eq!(estimate_tokens(9), 3);
    }
}
