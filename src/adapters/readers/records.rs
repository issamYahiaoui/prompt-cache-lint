//! Recorded files to request bodies: plain JSON request logs and recorded tapes.
//!
//! Accepted shapes, per file:
//! - one request body, or a JSON array of bodies or entries;
//! - JSON Lines, one body or entry per line;
//! - a tape object holding `interactions`, `entries` or `requests`.
//!
//! A body is an Anthropic Messages, OpenAI Chat Completions or OpenAI Responses request.
//! An entry is a body, or an object with a `request` holding `body` (object or JSON
//! string) and optionally `url`, `uri` or `path`. Entries without an LLM request body
//! (a model listing, a health check) are skipped.

use serde_json::Value;

/// One recorded request: the URL if the recording kept it, and the body.
#[derive(Debug, Clone, PartialEq)]
pub struct Recorded {
    /// 1-based position of the entry in its file.
    pub index: usize,
    pub url: Option<String>,
    pub body: Value,
}

const TAPE_KEYS: [&str; 3] = ["interactions", "entries", "requests"];
const URL_KEYS: [&str; 3] = ["url", "uri", "path"];

fn entries(doc: Value) -> Vec<Value> {
    match doc {
        Value::Array(items) => items,
        Value::Object(mut obj) => {
            for key in TAPE_KEYS {
                if let Some(Value::Array(items)) = obj.remove(key) {
                    return items;
                }
            }
            vec![Value::Object(obj)]
        }
        other => vec![other],
    }
}

fn body_of(value: &Value) -> Option<Value> {
    match value {
        Value::String(s) => serde_json::from_str(s).ok(),
        Value::Object(_) => Some(value.clone()),
        _ => None,
    }
}

fn url_of(value: &Value) -> Option<String> {
    URL_KEYS
        .iter()
        .find_map(|k| value.get(*k).and_then(Value::as_str))
        .map(str::to_string)
}

fn recorded(index: usize, entry: &Value) -> Option<Recorded> {
    if super::body::is_request_body(entry, None) {
        return Some(Recorded {
            index,
            url: None,
            body: entry.clone(),
        });
    }
    let req = entry.get("request").unwrap_or(entry);
    let body = req.get("body").and_then(body_of)?;
    let url = url_of(req).or_else(|| url_of(entry));
    super::body::is_request_body(&body, url.as_deref()).then_some(Recorded { index, url, body })
}

/// Parse a file's text. Returns an error message naming the first bad line.
pub fn parse_records(text: &str) -> Result<Vec<Recorded>, String> {
    let items = match serde_json::from_str::<Value>(text) {
        Ok(doc) => entries(doc),
        Err(whole) => {
            let mut items = Vec::new();
            for (n, line) in text
                .lines()
                .enumerate()
                .filter(|(_, l)| !l.trim().is_empty())
            {
                let v = serde_json::from_str(line).map_err(|e| {
                    if n == 0 {
                        format!("not JSON or JSON Lines: {whole}")
                    } else {
                        format!("line {}: {e}", n + 1)
                    }
                })?;
                items.push(v);
            }
            items
        }
    };
    Ok(items
        .iter()
        .enumerate()
        .filter_map(|(i, e)| recorded(i + 1, e))
        .collect())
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
    fn bad_line_is_named() {
        let err = parse_records(&format!("{BODY}\n{{oops")).expect_err("bad");
        assert!(err.starts_with("line 2"), "{err}");
    }
}
