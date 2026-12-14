//! Recorded files to request bodies: plain JSON request logs and recorded tapes.
//!
//! Accepted shapes, per file:
//! - one request body, or a JSON array of bodies or entries;
//! - JSON Lines, one body or entry per line;
//! - a tape object holding `interactions`, `entries` or `requests`.
//!
//! A body is an Anthropic Messages, OpenAI Chat Completions or OpenAI Responses request,
//! or a Messages body sent through Amazon Bedrock or Vertex AI (model id in the URL or in
//! `modelId`). An entry is a body, or an object with a `request` holding `body` (object or
//! JSON string) and optionally `url`, `uri` or `path`. Entries without an LLM request body
//! (a model listing, a health check) are skipped.

use std::collections::HashMap;

use serde_json::Value;
use serde_json::value::RawValue;

use super::platform;
use crate::domain::request::Position;

/// One recorded request: where it starts in its file, the URL if the recording kept it,
/// and the body.
#[derive(Debug, Clone, PartialEq)]
pub struct Recorded {
    /// 1-based position of the entry in its file.
    pub index: usize,
    pub position: Position,
    pub url: Option<String>,
    pub body: Value,
    /// The entry that wrapped the body, with the body taken out; `None` for a bare body.
    pub entry: Option<Value>,
}

const TAPE_KEYS: [&str; 3] = ["interactions", "entries", "requests"];
const URL_KEYS: [&str; 3] = ["url", "uri", "path"];

/// Line and column of byte offsets into one text.
struct Lines<'a> {
    text: &'a str,
    starts: Vec<usize>,
}

impl<'a> Lines<'a> {
    fn new(text: &'a str) -> Self {
        let breaks = text.match_indices('\n').map(|(i, _)| i + 1);
        Self {
            text,
            starts: std::iter::once(0).chain(breaks).collect(),
        }
    }

    /// Position of `part`, which must be a slice of the indexed text.
    fn of(&self, part: &str) -> Position {
        let offset = part.as_ptr() as usize - self.text.as_ptr() as usize;
        let line = self.starts.partition_point(|&s| s <= offset);
        let before = &self.text[self.starts[line - 1]..offset];
        Position {
            line,
            column: before.encode_utf16().count() + 1,
        }
    }
}

/// The entries of a whole-file JSON document, each still as its source text.
fn entries(doc: &RawValue) -> Vec<&RawValue> {
    let text = doc.get();
    if text.starts_with('[') {
        return serde_json::from_str(text).unwrap_or_default();
    }
    if text.starts_with('{') {
        let obj: HashMap<String, &RawValue> = serde_json::from_str(text).unwrap_or_default();
        let tape = TAPE_KEYS.iter().find_map(|key| {
            let raw = obj.get(*key)?;
            serde_json::from_str::<Vec<&RawValue>>(raw.get()).ok()
        });
        if let Some(items) = tape {
            return items;
        }
    }
    vec![doc]
}

/// Take the body out of its entry: an object, or a JSON string holding one.
fn take_body(slot: &mut Value) -> Option<Value> {
    match slot.take() {
        Value::String(s) => serde_json::from_str(&s).ok(),
        value @ Value::Object(_) => Some(value),
        _ => None,
    }
}

fn url_of(value: &Value) -> Option<String> {
    URL_KEYS
        .iter()
        .find_map(|k| value.get(*k).and_then(Value::as_str))
        .map(str::to_string)
}

fn recorded(index: usize, position: Position, mut entry: Value) -> Option<Recorded> {
    platform::adopt_model(&mut entry, None, None);
    if super::body::is_request_body(&entry, None) {
        return Some(Recorded {
            index,
            position,
            url: None,
            body: entry,
            entry: None,
        });
    }
    let url = entry
        .get("request")
        .and_then(url_of)
        .or_else(|| url_of(&entry));
    let req = match entry.get_mut("request") {
        Some(req) => req,
        None => &mut entry,
    };
    let mut body = req.get_mut("body").and_then(take_body)?;
    platform::adopt_model(&mut body, url.as_deref(), Some(&entry));
    super::body::is_request_body(&body, url.as_deref()).then_some(Recorded {
        index,
        position,
        url,
        body,
        entry: Some(entry),
    })
}

/// Each entry's source text: the items of a JSON document, or the lines of JSON Lines.
fn sources(text: &str) -> Result<Vec<&str>, String> {
    match serde_json::from_str::<&RawValue>(text) {
        Ok(doc) => Ok(entries(doc).into_iter().map(RawValue::get).collect()),
        Err(whole) => text
            .lines()
            .enumerate()
            .filter(|(_, l)| !l.trim().is_empty())
            .map(|(n, line)| match serde_json::from_str::<&RawValue>(line) {
                Ok(raw) => Ok(raw.get()),
                Err(_) if n == 0 => Err(format!("not JSON or JSON Lines: {whole}")),
                Err(e) => Err(format!("line {}: {e}", n + 1)),
            })
            .collect(),
    }
}

/// Parse a file's text. Returns an error message naming the first bad line.
pub fn parse_records(text: &str) -> Result<Vec<Recorded>, String> {
    let lines = Lines::new(text);
    let mut out = Vec::new();
    for (i, source) in sources(text)?.into_iter().enumerate() {
        // Each source already parsed once as JSON, so it parses again.
        let entry: Value = serde_json::from_str(source).map_err(|e| e.to_string())?;
        out.extend(recorded(i + 1, lines.of(source), entry));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    const BODY: &str = r#"{"model":"m","messages":[{"role":"user","content":"hi"}]}"#;

    #[test]
    fn reads_single_body_array_and_jsonl() {
        assert_eq!(parse_records(BODY).expect("single").len(), 1);
        assert_eq!(
            parse_records(&format!("[{BODY},{BODY}]"))
                .expect("array")
                .len(),
            2
        );
        let jsonl = format!("{BODY}\n\n{BODY}\n");
        let recs = parse_records(&jsonl).expect("jsonl");
        assert_eq!(recs.iter().map(|r| r.index).collect::<Vec<_>>(), vec![1, 2]);
        let lines: Vec<usize> = recs.iter().map(|r| r.position.line).collect();
        assert_eq!(lines, vec![1, 3]);
    }

    #[test]
    fn positions_point_at_each_entry() {
        let array = format!("[\n  {BODY},\n  {BODY}, {BODY}\n]");
        let at: Vec<(usize, usize)> = parse_records(&array)
            .expect("array")
            .iter()
            .map(|r| (r.position.line, r.position.column))
            .collect();
        let second = 3 + BODY.len() + 2;
        assert_eq!(at, vec![(2, 3), (3, 3), (3, second)]);

        // Columns count UTF-16 code units, as editors and SARIF do.
        let wide = format!("[\"é😀\", {BODY}]");
        let recs = parse_records(&wide).expect("wide");
        assert_eq!(recs[0].position.column, 9);
    }

    #[test]
    fn tape_entries_point_inside_the_tape() {
        let tape = format!("{{\"interactions\": [\n{{\"request\": {{\"body\": {BODY}}}}}\n]}}");
        let recs = parse_records(&tape).expect("tape");
        assert_eq!(recs[0].position, Position { line: 2, column: 1 });
        assert_eq!(
            parse_records(BODY).expect("single")[0].position,
            Position::default()
        );
    }

    #[test]
    fn reads_tape_with_string_bodies_and_skips_other_calls() {
        let tape = format!(
            r#"{{"interactions":[
                {{"request":{{"method":"GET","url":"/v1/models"}}}},
                {{"request":{{"method":"POST","url":"https://api.anthropic.com/v1/messages","body":{}}},"response":{{}}}}
            ]}}"#,
            serde_json::to_string(BODY).expect("string")
        );
        let recs = parse_records(&tape).expect("tape");
        assert_eq!(recs.len(), 1);
        assert_eq!(recs[0].index, 2);
        assert_eq!(
            recs[0].url.as_deref(),
            Some("https://api.anthropic.com/v1/messages")
        );
        // The entry around the body is kept, without the body, for conversation keys.
        let entry = recs[0].entry.as_ref().expect("wrapped");
        assert_eq!(entry.pointer("/request/method"), Some(&Value::from("POST")));
        assert_eq!(entry.pointer("/request/body"), Some(&Value::Null));
        assert_eq!(parse_records(BODY).expect("bare")[0].entry, None);
    }

    #[test]
    fn reads_responses_calls_and_skips_embeddings_in_a_tape() {
        let responses = r#"{"model":"m","input":"hi"}"#;
        let embeddings = r#"{"model":"e","input":"hi"}"#;
        let tape = format!(
            r#"{{"interactions":[
                {{"request":{{"method":"POST","url":"/v1/embeddings","body":{embeddings}}}}},
                {{"request":{{"method":"POST","url":"/v1/responses","body":{responses}}}}}
            ]}}"#
        );
        let recs = parse_records(&tape).expect("tape");
        assert_eq!(recs.len(), 1);
        assert_eq!(recs[0].index, 2);
        assert_eq!(recs[0].url.as_deref(), Some("/v1/responses"));
    }

    #[test]
    fn reads_bedrock_and_vertex_bodies_with_the_model_from_the_call() {
        let body = r#"{"anthropic_version":"bedrock-2023-05-31","max_tokens":5,"messages":[{"role":"user","content":"hi"}]}"#;
        let log = format!(
            r#"{{"request":{{"url":"/model/us.anthropic.claude-opus-5/invoke","body":{body}}}}}
{{"modelId":"global.anthropic.claude-sonnet-5-5","body":{}}}
{body}
{{"request":{{"url":"/model/amazon.nova-lite-v1%3A0/invoke","body":{{"inputText":"hi"}}}}}}"#,
            serde_json::to_string(body).expect("string")
        );
        let recs = parse_records(&log).expect("log");
        let models: Vec<&str> = recs
            .iter()
            .map(|r| r.body["model"].as_str().expect("model"))
            .collect();
        assert_eq!(
            models,
            vec![
                "us.anthropic.claude-opus-5",
                "global.anthropic.claude-sonnet-5-5",
                "unknown"
            ]
        );
    }

    #[test]
    fn bad_line_is_named() {
        let err = parse_records(&format!("{BODY}\n{{oops")).expect_err("bad");
        assert!(err.starts_with("line 2"), "{err}");
    }
}
