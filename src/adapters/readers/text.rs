//! `RequestSource` over text already in memory: a pasted log in the browser playground,
//! or a file `FileSource` has read.

use serde_json::Value;

use super::records::Recorded;
use super::{body, records};
use crate::application::ports::{RequestSource, RequestStream, SourceError};
use crate::domain::request::{Provider, Request};

/// One file of recorded requests held as text, in any shape `records` accepts.
pub struct TextSource<'a> {
    /// Stream name, used in request ids (`name#entry`).
    pub name: &'a str,
    pub text: &'a str,
    /// Force a provider instead of detecting it per request.
    pub provider: Option<Provider>,
    /// JSON Pointer to a conversation key. When set, the text splits into one stream per
    /// key value, so interleaved conversations are not compared with each other.
    pub group_by: Option<&'a str>,
}

/// The conversation key of a record: the value at `pointer` in the request body, or in the
/// entry that wraps it. Strings are used as written, other values as JSON text, and a
/// missing or `null` value gives no key.
fn group_key(record: &Recorded, pointer: &str) -> Option<String> {
    let value = record
        .body
        .pointer(pointer)
        .or_else(|| record.entry.as_ref()?.pointer(pointer))?;
    match value {
        Value::Null => None,
        Value::String(s) => Some(s.clone()),
        other => Some(other.to_string()),
    }
}

/// Split requests by key, each group in first-seen order and in file order inside it.
/// Requests without a key form one group of their own.
fn split(name: &str, keyed: Vec<(Option<String>, Request)>) -> Vec<RequestStream> {
    let mut groups: Vec<(Option<String>, Vec<Request>)> = Vec::new();
    for (key, request) in keyed {
        match groups.iter_mut().find(|(k, _)| *k == key) {
            Some((_, requests)) => requests.push(request),
            None => groups.push((key, vec![request])),
        }
    }
    groups
        .into_iter()
        .map(|(key, requests)| RequestStream {
            name: match key {
                Some(k) => format!("{name} [{k}]"),
                None => format!("{name} [no key]"),
            },
            requests,
        })
        .collect()
}

impl TextSource<'_> {
    fn parse_error(&self, message: String) -> SourceError {
        SourceError::Parse {
            path: self.name.to_string(),
            message,
        }
    }

    fn request(&self, r: &Recorded) -> Result<Request, SourceError> {
        let provider = self
            .provider
            .unwrap_or_else(|| body::detect(r.url.as_deref(), &r.body));
        body::parse(
            format!("{}#{}", self.name, r.index),
            provider,
            r.body.clone(),
        )
        .map(|req| Request {
            position: r.position,
            ..req
        })
        .map_err(|e| self.parse_error(format!("entry {}: {e}", r.index)))
    }

    /// Parse the text into one stream, or one per conversation key with `group_by`.
    pub fn streams(&self) -> Result<Vec<RequestStream>, SourceError> {
        let recs = records::parse_records(self.text).map_err(|m| self.parse_error(m))?;
        let keyed = recs
            .iter()
            .map(|r| {
                Ok((
                    self.group_by.and_then(|p| group_key(r, p)),
                    self.request(r)?,
                ))
            })
            .collect::<Result<Vec<_>, SourceError>>()?;
        if self.group_by.is_some() {
            return Ok(split(self.name, keyed));
        }
        Ok(vec![RequestStream {
            name: self.name.to_string(),
            requests: keyed.into_iter().map(|(_, r)| r).collect(),
        }])
    }
}

impl RequestSource for TextSource<'_> {
    fn load(&self) -> Result<Vec<RequestStream>, SourceError> {
        self.streams()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BODY: &str = r#"{"model":"m","messages":[{"role":"user","content":"hi"}]}"#;

    #[test]
    fn names_requests_after_the_stream() {
        let text = format!("{BODY}\n{BODY}\n");
        let source = TextSource {
            name: "pasted",
            text: &text,
            provider: None,
            group_by: None,
        };
        let streams = source.load().expect("loads");
        assert_eq!(streams.len(), 1);
        assert_eq!(streams[0].requests[1].id, "pasted#2");
    }

    #[test]
    fn bad_text_is_a_parse_error_naming_the_stream() {
        let source = TextSource {
            name: "pasted",
            text: "{not json",
            provider: None,
            group_by: None,
        };
        let err = source.load().expect_err("bad text");
        assert!(matches!(err, SourceError::Parse { .. }));
        assert!(err.to_string().starts_with("pasted: "), "{err}");
    }

    fn body(user: &str, turn: &str) -> String {
        format!(
            r#"{{"model":"m","metadata":{{"user_id":"{user}"}},"messages":[{{"role":"user","content":"{turn}"}}]}}"#
        )
    }

    fn grouped(text: &str, pointer: &str) -> Vec<RequestStream> {
        TextSource {
            name: "log",
            text,
            provider: None,
            group_by: Some(pointer),
        }
        .load()
        .expect("loads")
    }

    fn ids(stream: &RequestStream) -> Vec<&str> {
        stream.requests.iter().map(|r| r.id.as_str()).collect()
    }

    #[test]
    fn group_by_splits_interleaved_conversations_in_first_seen_order() {
        let text = [
            body("b", "1"),
            body("a", "1"),
            body("b", "2"),
            BODY.to_string(),
            body("a", "2"),
        ]
        .join("\n");
        let streams = grouped(&text, "/metadata/user_id");
        let names: Vec<&str> = streams.iter().map(|s| s.name.as_str()).collect();
        assert_eq!(names, vec!["log [b]", "log [a]", "log [no key]"]);
        assert_eq!(ids(&streams[0]), vec!["log#1", "log#3"]);
        assert_eq!(ids(&streams[1]), vec!["log#2", "log#5"]);
        assert_eq!(ids(&streams[2]), vec!["log#4"]);
    }

    #[test]
    fn group_key_is_read_from_the_entry_around_the_body() {
        let entry = |session: &str| {
            format!(r#"{{"session":{session},"request":{{"url":"/v1/messages","body":{BODY}}}}}"#)
        };
        let text = [entry("7"), entry("null"), entry("7")].join("\n");
        let streams = grouped(&text, "/session");
        let names: Vec<&str> = streams.iter().map(|s| s.name.as_str()).collect();
        assert_eq!(names, vec!["log [7]", "log [no key]"]);
        assert_eq!(ids(&streams[0]), vec!["log#1", "log#3"]);
    }

    #[test]
    fn without_group_by_one_file_is_one_stream() {
        let text = [body("a", "1"), body("b", "1")].join("\n");
        let source = TextSource {
            name: "log",
            text: &text,
            provider: None,
            group_by: None,
        };
        let streams = source.load().expect("loads");
        assert_eq!(streams.len(), 1);
        assert_eq!(streams[0].name, "log");
    }
}
