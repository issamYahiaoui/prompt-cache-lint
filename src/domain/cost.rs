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
    /// Price of writing a token to the 1-hour cache. Tables written before it was
    /// tracked leave it out; the provider then charges twice the input price.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cache_write_1h: Option<f64>,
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

impl ModelPrice {
    /// 1-hour write price: the table's value, or twice the input price when absent.
    pub fn one_hour_write(&self) -> f64 {
        self.cache_write_1h.unwrap_or(self.input * 2.0)
    }
}

/// Cached tokens a request lost, and how many of them go back into a 1-hour entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct LostTokens {
    pub total: u64,
    /// Part of `total` written again at the 1-hour price; never more than `total`.
    pub one_hour: u64,
}

impl PriceTable {
    /// Minimum cacheable prefix for `model` in tokens; 0 when unknown or unpriced.
    pub fn min_cache_tokens(&self, model: &str) -> u64 {
        self.lookup(model)
            .and_then(|p| p.min_cache_tokens)
            .unwrap_or(0)
    }

    /// Exact id, or the longest id that prefixes `model` followed by `-`, after reducing a
    /// Bedrock or Vertex AI id to the Claude API id it names (see [`api_model_id`]).
    pub fn lookup(&self, model: &str) -> Option<&ModelPrice> {
        let model = api_model_id(model);
        let model = model.as_str();
        self.models
            .iter()
            .filter(|p| {
                model == p.id || (model.starts_with(&p.id) && model[p.id.len()..].starts_with('-'))
            })
            .max_by_key(|p| p.id.len())
    }
}

/// The Claude API id behind a Bedrock or Vertex AI model id, so one price table covers all
/// three. Bedrock: an inference profile ARN keeps the part after its last `/`, a
/// `global.`/`us.`/`eu.`/... routing prefix and the `anthropic.` vendor prefix go, and so does
/// a `-v1` or `-v1:0` version suffix. Vertex AI: a resource path keeps its last segment and
/// the `@` before a snapshot date becomes `-`. Other ids come back unchanged.
pub fn api_model_id(model: &str) -> String {
    let id = model.rsplit('/').next().unwrap_or(model);
    let id = match id.find("anthropic.") {
        Some(at) if at == 0 || id[..at].ends_with('.') => &id[at + "anthropic.".len()..],
        _ => id,
    };
    let id = match id.rsplit_once(':') {
        Some((head, tail)) if is_digits(tail) => head,
        _ => id,
    };
    let id = match id.rsplit_once("-v") {
        Some((head, tail)) if is_digits(tail) => head,
        _ => id,
    };
    id.replacen('@', "-", 1)
}

fn is_digits(text: &str) -> bool {
    !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit())
}

/// Tokens estimated from bytes: four bytes per token, rounded up.
pub fn estimate_tokens(bytes: usize) -> u64 {
    bytes.div_ceil(4) as u64
}

/// Extra spend caused by sending `lost` tokens uncached instead of reading them from
/// cache, rounded to a millionth of a dollar. With explicit caching a miss writes the cache
/// again, so a miss costs the write price of the entry's lifetime; automatic caching has
/// no lifetime choice and a miss costs the input price.
pub fn wasted_usd(price: &ModelPrice, provider: Provider, lost: LostTokens) -> f64 {
    let per_million =
        |tokens: u64, miss: f64| tokens as f64 / 1_000_000.0 * (miss - price.cache_read);
    let usd = match provider {
        Provider::Anthropic => {
            let one_hour = lost.one_hour.min(lost.total);
            per_million(one_hour, price.one_hour_write())
                + per_million(lost.total - one_hour, price.cache_write)
        }
        Provider::Openai => per_million(lost.total, price.input),
    };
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
            cache_write_1h: None,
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
    fn platform_ids_price_as_their_claude_api_id() {
        for (platform, api) in [
            ("global.anthropic.claude-opus-5-5", "claude-opus-5-5"),
            ("us.anthropic.claude-opus-5", "claude-opus-5"),
            ("anthropic.claude-opus-4-6-v1", "claude-opus-4-6"),
            (
                "jp.anthropic.claude-haiku-4-5-20251001-v1:0",
                "claude-haiku-4-5-20251001",
            ),
            (
                "arn:aws:bedrock:us-east-1:123456789012:inference-profile/eu.anthropic.claude-sonnet-5-5",
                "claude-sonnet-5-5",
            ),
            ("claude-haiku-4-5@20251001", "claude-haiku-4-5-20251001"),
            (
                "projects/p/locations/global/publishers/anthropic/models/claude-opus-5-5",
                "claude-opus-5-5",
            ),
            ("claude-opus-5-5", "claude-opus-5-5"),
            ("gpt-5", "gpt-5"),
            ("notanthropic.claude-opus-5", "notanthropic.claude-opus-5"),
            ("my-model-vx", "my-model-vx"),
        ] {
            assert_eq!(api_model_id(platform), api, "{platform}");
        }
        let t = table();
        assert_eq!(
            t.lookup("global.anthropic.claude-opus-5-5")
                .map(|p| p.input),
            Some(4.0)
        );
        assert_eq!(
            t.lookup("claude-opus-5@20260101").map(|p| p.input),
            Some(5.0)
        );
        assert!(t.lookup("unknown").is_none());
    }

    #[test]
    fn waste_uses_write_price_for_explicit_caching() {
        let t = table();
        let p = t.lookup("claude-opus-5").expect("priced");
        let million = LostTokens {
            total: 1_000_000,
            one_hour: 0,
        };
        let explicit = wasted_usd(p, Provider::Anthropic, million);
        let automatic = wasted_usd(p, Provider::Openai, million);
        assert!((explicit - 5.75).abs() < 1e-9);
        assert!((automatic - 4.5).abs() < 1e-9);
        assert_eq!(estimate_tokens(9), 3);
    }

    #[test]
    fn one_hour_writes_use_the_one_hour_price() {
        let mut p = table().lookup("claude-opus-5").expect("priced").clone();
        let split = LostTokens {
            total: 1_000_000,
            one_hour: 400_000,
        };
        // Absent from the table: twice the input price, 10.0.
        // 0.4 * (10.0 - 0.5) + 0.6 * (6.25 - 0.5) = 3.8 + 3.45
        assert!((wasted_usd(&p, Provider::Anthropic, split) - 7.25).abs() < 1e-9);
        p.cache_write_1h = Some(12.0);
        // 0.4 * (12.0 - 0.5) + 0.6 * 5.75 = 4.6 + 3.45
        assert!((wasted_usd(&p, Provider::Anthropic, split) - 8.05).abs() < 1e-9);
        // Automatic caching has no 1-hour entries.
        assert!((wasted_usd(&p, Provider::Openai, split) - 4.5).abs() < 1e-9);
        let all = LostTokens {
            total: 10,
            one_hour: 99,
        };
        assert!((wasted_usd(&p, Provider::Anthropic, all) - 0.000115).abs() < 1e-12);
    }
}
