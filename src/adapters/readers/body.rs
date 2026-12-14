//! Provider request bodies (Anthropic Messages, also through Bedrock and Vertex AI, and OpenAI
//! Chat Completions and Responses) to `Request`.

use serde::Deserialize;
use serde_json::Value;

use crate::domain::request::{CacheTtl, Position, Provider, Request, Segment, SegmentKind};

/// Text, or a list of content blocks.
#[derive(Debug, Deserialize)]
#[serde(untagged)]
pub(super) enum Content {
    Text(String),
    Blocks(Vec<Value>),
}

#[derive(Debug, Deserialize)]
struct AnthropicMessage {
    role: String,
    content: Content,
}

#[derive(Debug, Deserialize)]
struct AnthropicBody {
    model: String,
    #[serde(default)]
    system: Option<Content>,
    #[serde(default)]
    tools: Vec<Value>,
    messages: Vec<AnthropicMessage>,
}

/// Remove `cache_control` (it marks a breakpoint, it is not prompt content) and
/// return the canonical JSON text plus the breakpoint's lifetime, if one was present.
fn canonical(block: &Value) -> (String, Option<CacheTtl>) {
    let mut block = block.clone();
    let breakpoint = block
        .as_object_mut()
        .and_then(|o| o.remove("cache_control"))
        .map(|c| ttl_of(&c));
    (block.to_string(), breakpoint)
}

/// `"ttl": "1h"` asks for a 1-hour entry; anything else gets the 5-minute default.
fn ttl_of(cache_control: &Value) -> CacheTtl {
    match cache_control.get("ttl").and_then(Value::as_str) {
        Some("1h") => CacheTtl::OneHour,
        _ => CacheTtl::FiveMinutes,
    }
}

fn block_segment(kind: SegmentKind, label: String, block: &Value) -> Segment {
    let (json, breakpoint) = canonical(block);
    let text = match (block.get("type"), block.get("text")) {
        (Some(Value::String(t)), Some(Value::String(text))) if t == "text" => text.clone(),
        _ => json,
    };
    Segment {
        kind,
        label,
        text,
        breakpoint,
        tool_name: None,
    }
}

fn content_segments(kind: SegmentKind, label: &str, content: &Content) -> Vec<Segment> {
    match content {
        Content::Text(text) => vec![Segment {
            kind,
            label: label.to_string(),
            text: text.clone(),
            breakpoint: None,
            tool_name: None,
        }],
        Content::Blocks(blocks) => blocks
            .iter()
            .enumerate()
            .map(|(i, b)| block_segment(kind, format!("{label}[{i}]"), b))
            .collect(),
    }
}

pub(super) fn tool_segments(tools: &[Value], name_of: fn(&Value) -> Option<&str>) -> Vec<Segment> {
    tools
        .iter()
        .enumerate()
        .map(|(i, t)| {
            let (text, breakpoint) = canonical(t);
            Segment {
                kind: SegmentKind::Tool,
                label: format!("tools[{i}]"),
                text,
                breakpoint,
                tool_name: Some(name_of(t).unwrap_or("?").to_string()),
            }
        })
        .collect()
}

fn anthropic(id: String, body: Value) -> Result<Request, String> {
    let b: AnthropicBody = serde_json::from_value(body).map_err(|e| e.to_string())?;
    let mut segments = tool_segments(&b.tools, |t| t.get("name").and_then(Value::as_str));
    if let Some(system) = &b.system {
        segments.extend(content_segments(SegmentKind::System, "system", system));
    }
    for (i, m) in b.messages.iter().enumerate() {
        let label = format!("messages[{i}]");
        let mut segs = content_segments(SegmentKind::Message, &label, &m.content);
        if let Some(first) = segs.first_mut() {
            first.text.insert_str(0, &format!("{}: ", m.role));
        }
        segments.extend(segs);
    }
    Ok(Request {
        id,
        position: Position::default(),
        provider: Provider::Anthropic,
        model: b.model,
        segments,
    })
}

/// Guess the provider from the request URL, then from the body's shape.
pub fn detect(url: Option<&str>, body: &Value) -> Provider {
    if let Some(url) = url {
        if url.contains("/chat/completions") || url.contains("/responses") {
            return Provider::Openai;
        }
        if url.contains("/messages") || super::platform::is_platform_url(url) {
            return Provider::Anthropic;
        }
    }
    let text = body.to_string();
    let anthropic_shape = body.get("system").is_some()
        || body.get("anthropic_version").is_some()
        || text.contains("\"cache_control\"")
        || text.contains("\"input_schema\"");
    if anthropic_shape {
        Provider::Anthropic
    } else {
        Provider::Openai
    }
}

/// True when a JSON value looks like an LLM request body: `messages` (Messages, Chat
/// Completions) or `input` (Responses) next to a `model`. Embeddings and moderation
/// requests also send `model` and `input`, so an `input` body counts only when the URL
/// says `/responses`, or when it has `instructions` or a list of input items (objects).
pub fn is_request_body(v: &Value, url: Option<&str>) -> bool {
    if !v.get("model").is_some_and(Value::is_string) {
        return false;
    }
    if v.get("messages").is_some_and(Value::is_array) {
        return true;
    }
    let Some(input) = v.get("input") else {
        return false;
    };
    let items = input
        .as_array()
        .is_some_and(|items| !items.is_empty() && items.iter().all(Value::is_object));
    let text = input.is_string();
    let responses_url = url.is_some_and(|u| u.contains("/responses"));
    let instructions = v.get("instructions").is_some_and(Value::is_string);
    items || (text && (responses_url || instructions))
}

/// Parse one request body.
pub fn parse(id: String, provider: Provider, body: Value) -> Result<Request, String> {
    match provider {
        Provider::Anthropic => anthropic(id, body),
        Provider::Openai => super::openai::parse(id, body),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn anthropic_body_keeps_order_and_breakpoints() {
        let body = json!({
            "model": "claude-sonnet-5-5",
            "max_tokens": 10,
            "tools": [{"name": "search", "input_schema": {"type": "object"}}],
            "system": [{"type": "text", "text": "Be brief.", "cache_control": {"type": "ephemeral"}}],
            "messages": [{"role": "user", "content": "hi"}]
        });
        assert_eq!(detect(None, &body), Provider::Anthropic);
        let r = parse("x#1".into(), Provider::Anthropic, body).expect("parses");
        let labels: Vec<&str> = r.segments.iter().map(|s| s.label.as_str()).collect();
        assert_eq!(labels, vec!["tools[0]", "system[0]", "messages[0]"]);
        assert_eq!(r.segments[1].text, "Be brief.");
        assert_eq!(r.segments[1].breakpoint, Some(CacheTtl::FiveMinutes));
        assert_eq!(r.segments[0].breakpoint, None);
        assert_eq!(r.tool_names(), vec!["search"]);
        assert!(!r.segments[0].text.contains("cache_control"));
    }

    #[test]
    fn one_hour_ttl_is_read_from_cache_control() {
        let body = json!({
            "model": "claude-sonnet-5-5",
            "max_tokens": 10,
            "tools": [{"name": "search", "cache_control": {"type": "ephemeral", "ttl": "1h"}}],
            "system": [{"type": "text", "text": "Be brief.",
                        "cache_control": {"type": "ephemeral", "ttl": "5m"}}],
            "messages": [{"role": "user", "content": "hi"}]
        });
        let r = parse("x#1".into(), Provider::Anthropic, body).expect("parses");
        assert_eq!(r.segments[0].breakpoint, Some(CacheTtl::OneHour));
        assert_eq!(r.segments[1].breakpoint, Some(CacheTtl::FiveMinutes));
        assert!(!r.segments[0].text.contains("ttl"));
        assert_eq!(r.last_one_hour_end(), Some(r.offsets()[1]));
    }

    #[test]
    fn embeddings_and_moderations_are_not_requests() {
        let embeddings = json!({"model": "text-embedding-3-small", "input": ["a", "b"]});
        let moderation = json!({"model": "omni-moderation-latest", "input": "text"});
        assert!(!is_request_body(&embeddings, None));
        assert!(!is_request_body(&embeddings, Some("/v1/embeddings")));
        assert!(!is_request_body(&moderation, None));
        assert!(!is_request_body(&moderation, Some("/v1/moderations")));
        assert!(is_request_body(&moderation, Some("/v1/responses")));
    }

    #[test]
    fn url_decides_provider() {
        let body = json!({"model": "m", "messages": []});
        assert_eq!(
            detect(Some("https://api.anthropic.com/v1/messages"), &body),
            Provider::Anthropic
        );
        assert_eq!(
            detect(Some("/v1/chat/completions"), &body),
            Provider::Openai
        );
        assert_eq!(
            detect(Some("https://api.openai.com/v1/responses"), &body),
            Provider::Openai
        );
    }

    #[test]
    fn platform_calls_are_anthropic() {
        let body = json!({"model": "m", "anthropic_version": "vertex-2023-10-16", "messages": []});
        assert_eq!(detect(None, &body), Provider::Anthropic);
        let plain = json!({"model": "m", "messages": []});
        assert_eq!(
            detect(
                Some("/model/global.anthropic.claude-opus-5-5/invoke"),
                &plain
            ),
            Provider::Anthropic
        );
        assert_eq!(
            detect(
                Some("/publishers/anthropic/models/claude-opus-5-5:streamRawPredict"),
                &plain
            ),
            Provider::Anthropic
        );
    }

    #[test]
    fn malformed_body_is_an_error() {
        let body = json!({"model": "m", "messages": [{"content": "no role"}]});
        assert!(parse("x".into(), Provider::Anthropic, body.clone()).is_err());
        assert!(parse("x".into(), Provider::Openai, body).is_err());
    }
}
