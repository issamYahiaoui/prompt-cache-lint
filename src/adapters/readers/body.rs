//! Provider request bodies (Anthropic Messages, OpenAI Chat Completions) to `Request`.

use serde::Deserialize;
use serde_json::Value;

use crate::domain::request::{Provider, Request, Segment, SegmentKind};

/// Text, or a list of content blocks.
#[derive(Debug, Deserialize)]
#[serde(untagged)]
enum Content {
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

#[derive(Debug, Deserialize)]
struct OpenAiBody {
    model: String,
    #[serde(default)]
    tools: Vec<Value>,
    messages: Vec<Value>,
}

#[derive(Debug, Deserialize)]
struct OpenAiMessage {
    role: String,
    #[serde(default)]
    content: Option<Content>,
}

/// Remove `cache_control` (it marks a breakpoint, it is not prompt content) and
/// return the canonical JSON text plus whether a breakpoint was present.
fn canonical(block: &Value) -> (String, bool) {
    let mut block = block.clone();
    let breakpoint = block
        .as_object_mut()
        .and_then(|o| o.remove("cache_control"))
        .is_some();
    (block.to_string(), breakpoint)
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
            breakpoint: false,
            tool_name: None,
        }],
        Content::Blocks(blocks) => blocks
            .iter()
            .enumerate()
            .map(|(i, b)| block_segment(kind, format!("{label}[{i}]"), b))
            .collect(),
    }
}

fn tool_segments(tools: &[Value], name_of: fn(&Value) -> Option<&str>) -> Vec<Segment> {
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
        provider: Provider::Anthropic,
        model: b.model,
        segments,
    })
}

fn openai(id: String, body: Value) -> Result<Request, String> {
    let b: OpenAiBody = serde_json::from_value(body).map_err(|e| e.to_string())?;
    let mut segments = tool_segments(&b.tools, |t| {
        t.pointer("/function/name")
            .or_else(|| t.get("name"))
            .and_then(Value::as_str)
    });
    let mut leading_system = true;
    for (i, raw) in b.messages.iter().enumerate() {
        let m: OpenAiMessage =
            serde_json::from_value(raw.clone()).map_err(|e| format!("messages[{i}]: {e}"))?;
        leading_system &= m.role == "system" || m.role == "developer";
        let kind = if leading_system {
            SegmentKind::System
        } else {
            SegmentKind::Message
        };
        let text = match &m.content {
            Some(Content::Text(t)) => format!("{}: {t}", m.role),
            _ => raw.to_string(),
        };
        segments.push(Segment {
            kind,
            label: format!("messages[{i}]"),
            text,
            breakpoint: false,
            tool_name: None,
        });
    }
    Ok(Request {
        id,
        provider: Provider::Openai,
        model: b.model,
        segments,
    })
}

/// Guess the provider from the request URL, then from the body's shape.
pub fn detect(url: Option<&str>, body: &Value) -> Provider {
    if let Some(url) = url {
        if url.contains("/chat/completions") {
            return Provider::Openai;
        }
        if url.contains("/messages") {
            return Provider::Anthropic;
        }
    }
    let text = body.to_string();
    let anthropic_shape = body.get("system").is_some()
        || text.contains("\"cache_control\"")
        || text.contains("\"input_schema\"");
    if anthropic_shape {
        Provider::Anthropic
    } else {
        Provider::Openai
    }
}

/// True when a JSON value looks like an LLM request body.
pub fn is_request_body(v: &Value) -> bool {
    v.get("messages").is_some_and(Value::is_array) && v.get("model").is_some_and(Value::is_string)
}

/// Parse one request body.
pub fn parse(id: String, provider: Provider, body: Value) -> Result<Request, String> {
    match provider {
        Provider::Anthropic => anthropic(id, body),
        Provider::Openai => openai(id, body),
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
        assert!(r.segments[1].breakpoint);
        assert_eq!(r.tool_names(), vec!["search"]);
        assert!(!r.segments[0].text.contains("cache_control"));
    }

    #[test]
    fn openai_body_marks_leading_system_messages() {
        let body = json!({
            "model": "gpt-test",
            "tools": [{"type": "function", "function": {"name": "fetch", "parameters": {}}}],
            "messages": [
                {"role": "system", "content": "You are terse."},
                {"role": "user", "content": [{"type": "text", "text": "hi"}]},
                {"role": "system", "content": "late"}
            ]
        });
        assert_eq!(detect(None, &body), Provider::Openai);
        let r = parse("x#1".into(), Provider::Openai, body).expect("parses");
        let kinds: Vec<SegmentKind> = r.segments.iter().map(|s| s.kind).collect();
        assert_eq!(
            kinds,
            vec![
                SegmentKind::Tool,
                SegmentKind::System,
                SegmentKind::Message,
                SegmentKind::Message
            ]
        );
        assert_eq!(r.tool_names(), vec!["fetch"]);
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
    }

    #[test]
    fn malformed_body_is_an_error() {
        let body = json!({"model": "m", "messages": [{"content": "no role"}]});
        assert!(parse("x".into(), Provider::Anthropic, body).is_err());
    }
}
