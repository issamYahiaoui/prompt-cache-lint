//! `RequestSource` over text already in memory: a pasted log in the browser playground,
//! or a file `FileSource` has read.

use super::{body, records};
use crate::application::ports::{RequestSource, RequestStream, SourceError};
use crate::domain::request::{Provider, Request};

/// One stream of recorded requests held as text, in any shape `records` accepts.
pub struct TextSource<'a> {
    /// Stream name, used in request ids (`name#entry`).
    pub name: &'a str,
    pub text: &'a str,
    /// Force a provider instead of detecting it per request.
    pub provider: Option<Provider>,
}

impl TextSource<'_> {
    /// Parse the text into one stream.
    pub fn stream(&self) -> Result<RequestStream, SourceError> {
        let parse_error = |message: String| SourceError::Parse {
            path: self.name.to_string(),
            message,
        };
        let recs = records::parse_records(self.text).map_err(parse_error)?;
        let requests = recs
            .into_iter()
            .map(|r| {
                let provider = self
                    .provider
                    .unwrap_or_else(|| body::detect(r.url.as_deref(), &r.body));
                body::parse(format!("{}#{}", self.name, r.index), provider, r.body)
                    .map(|req| Request {
                        position: r.position,
                        ..req
                    })
                    .map_err(|e| parse_error(format!("entry {}: {e}", r.index)))
            })
            .collect::<Result<_, _>>()?;
        Ok(RequestStream {
            name: self.name.to_string(),
            requests,
        })
    }
}

impl RequestSource for TextSource<'_> {
    fn load(&self) -> Result<Vec<RequestStream>, SourceError> {
        Ok(vec![self.stream()?])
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
        };
        let err = source.load().expect_err("bad text");
        assert!(matches!(err, SourceError::Parse { .. }));
        assert!(err.to_string().starts_with("pasted: "), "{err}");
    }
}
