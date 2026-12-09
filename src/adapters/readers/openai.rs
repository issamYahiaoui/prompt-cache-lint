//! OpenAI request bodies: Chat Completions (`messages`) and Responses (`input` and
//! `instructions`). Both use automatic prefix caching.

use serde::Deserialize;
use serde_json::Value;

use super::body::{Content, tool_segments};
use crate::domain::request::{Position, Provider, Request, Segment, SegmentKind};

#[derive(Debug, Deserialize)]
struct OpenAiBody {
    model: String,
    #[serde(default)]
    tools: Vec<Value>,
    messages: Vec<Value>,
}

/// `input` of an OpenAI Responses request: a string, or a list of input items.
#[derive(Debug, Deserialize)]
#[serde(untagged)]
enum ResponsesInput {
    Text(String),
    Items(Vec<Value>),
}

#[derive(Debug, Deserialize)]
struct ResponsesBody {
    model: String,
    #[serde(default)]
    instructions: Option<String>,
    #[serde(default)]
    tools: Vec<Value>,
    input: ResponsesInput,
}

/// A chat message, or a Responses input item. Items such as `function_call` carry no role.
#[derive(Debug, Deserialize)]
struct OpenAiItem {
    #[serde(default)]
    role: Option<String>,
    #[serde(default)]
    content: Option<Content>,
}

fn openai_tool_name(tool: &Value) -> Option<&str> {
    tool.pointer("/function/name")
        .or_else(|| tool.get("name"))
        .and_then(Value::as_str)
}

/// Segments for chat messages or Responses input items. Leading `system` and `developer`
/// items belong to the system region; the first other item ends it.
fn item_segments(
    prefix: &str,
    items: &[Value],
    require_role: bool,
) -> Result<Vec<Segment>, String> {
    let mut leading_system = true;
    let mut segments = Vec::with_capacity(items.len());
    for (i, raw) in items.iter().enumerate() {
        let label = format!("{prefix}[{i}]");
        let item: OpenAiItem =
            serde_json::from_value(raw.clone()).map_err(|e| format!("{label}: {e}"))?;
        let role = item.role.as_deref();
        if require_role && role.is_none() {
            return Err(format!("{label}: missing field `role`"));
        }
        leading_system &= matches!(role, Some("system" | "developer"));
        let kind = if leading_system {
            SegmentKind::System
        } else {
            SegmentKind::Message
        };
        let text = match (role, &item.content) {
            (Some(role), Some(Content::Text(t))) => format!("{role}: {t}"),
            _ => raw.to_string(),
        };
        segments.push(Segment {
            kind,
            label,
            text,
            breakpoint: false,
            tool_name: None,
        });
    }
    Ok(segments)
}

fn chat_completions(id: String, body: Value) -> Result<Request, String> {
    let b: OpenAiBody = serde_json::from_value(body).map_err(|e| e.to_string())?;
    let mut segments = tool_segments(&b.tools, openai_tool_name);
    segments.extend(item_segments("messages", &b.messages, true)?);
    Ok(Request {
        id,
        position: Position::default(),
        provider: Provider::Openai,
        model: b.model,
        segments,
    })
}

/// Responses API: `instructions` is a system message placed before `input`.
fn responses(id: String, body: Value) -> Result<Request, String> {
    let b: ResponsesBody = serde_json::from_value(body).map_err(|e| e.to_string())?;
    let mut segments = tool_segments(&b.tools, openai_tool_name);
    if let Some(instructions) = b.instructions {
        segments.push(Segment {
            kind: SegmentKind::System,
            label: "instructions".to_string(),
            text: instructions,
            breakpoint: false,
            tool_name: None,
        });
    }
    match &b.input {
        ResponsesInput::Text(text) => segments.push(Segment {
            kind: SegmentKind::Message,
            label: "input".to_string(),
            text: format!("user: {text}"),
            breakpoint: false,
            tool_name: None,
        }),
        ResponsesInput::Items(items) => segments.extend(item_segments("input", items, false)?),
    }
    Ok(Request {
        id,
        position: Position::default(),
        provider: Provider::Openai,
        model: b.model,
        segments,
    })
}

/// Parse a Chat Completions or Responses body.
pub(super) fn parse(id: String, body: Value) -> Result<Request, String> {
    if body.get("messages").is_none() && body.get("input").is_some() {
        responses(id, body)
    } else {
        chat_completions(id, body)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::adapters::readers::body::{detect, is_request_body};
    use serde_json::json;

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
        let r = parse("x#1".into(), body).expect("parses");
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
    fn responses_body_puts_instructions_in_the_system_region() {
        let body = json!({
            "model": "gpt-test",
            "instructions": "You are terse.",
            "tools": [{"type": "function", "name": "fetch", "parameters": {}, "strict": true}],
            "input": [
                {"role": "developer", "content": "Cite sources."},
                {"type": "message", "role": "user", "content": [{"type": "input_text", "text": "hi"}]},
                {"type": "function_call", "call_id": "c1", "name": "fetch", "arguments": "{}"},
                {"role": "system", "content": "late"}
            ]
        });
        assert!(is_request_body(&body, None));
        assert_eq!(detect(None, &body), Provider::Openai);
        let r = parse("x#1".into(), body).expect("parses");
        let labels: Vec<&str> = r.segments.iter().map(|s| s.label.as_str()).collect();
        assert_eq!(
            labels,
            vec![
                "tools[0]",
                "instructions",
                "input[0]",
                "input[1]",
                "input[2]",
                "input[3]"
            ]
        );
        let kinds: Vec<SegmentKind> = r.segments.iter().map(|s| s.kind).collect();
        assert_eq!(
            kinds,
            vec![
                SegmentKind::Tool,
                SegmentKind::System,
                SegmentKind::System,
                SegmentKind::Message,
                SegmentKind::Message,
                SegmentKind::Message
            ]
        );
        assert_eq!(r.segments[1].text, "You are terse.");
        assert_eq!(r.segments[2].text, "developer: Cite sources.");
        assert_eq!(r.tool_names(), vec!["fetch"]);
    }

    #[test]
    fn responses_string_input_is_a_user_message() {
        let body = json!({"model": "gpt-test", "instructions": "Be brief.", "input": "hi"});
        assert!(is_request_body(&body, None));
        let r = parse("x#1".into(), body).expect("parses");
        assert_eq!(r.segments[1].label, "input");
        assert_eq!(r.segments[1].text, "user: hi");
        assert_eq!(r.segments[1].kind, SegmentKind::Message);
    }
}
