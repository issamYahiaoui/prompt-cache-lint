//! Anthropic Messages bodies sent through Amazon Bedrock (`InvokeModel`) and Google Cloud
//! Vertex AI (`rawPredict`).
//!
//! Both platforms take the Messages body with two differences: the model id moves out of
//! the body into the URL (or the SDK call's `modelId`), and the body carries an
//! `anthropic_version` instead. Reading such a body means putting the model id back, so
//! the rest of the reader treats it as an ordinary Anthropic request.

use serde_json::Value;

/// Model id used when a platform body was recorded without its URL or `modelId`.
pub const UNKNOWN_MODEL: &str = "unknown";

/// Keys of an SDK call record that hold the model id (`invoke_model(modelId=...)`).
const MODEL_ID_KEYS: [&str; 2] = ["modelId", "model_id"];

/// Vertex AI methods that take a Messages body.
const VERTEX_METHODS: [&str; 2] = [":rawPredict", ":streamRawPredict"];

/// True for a Messages body with `anthropic_version` and no `model`: the shape Bedrock
/// `InvokeModel` and Vertex AI `rawPredict` take.
pub fn is_platform_body(body: &Value) -> bool {
    body.get("model").is_none()
        && body.get("anthropic_version").is_some_and(Value::is_string)
        && body.get("messages").is_some_and(Value::is_array)
}

/// True when the URL is a Bedrock `InvokeModel` or Vertex AI `rawPredict` call.
pub fn is_platform_url(url: &str) -> bool {
    bedrock_model(url).is_some() || vertex_model(url).is_some()
}

/// Decode `%XX` escapes. AWS SDKs escape the `:` and `/` of model ids and ARNs in the path.
fn percent_decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        let hex = bytes
            .get(i + 1..i + 3)
            .and_then(|h| std::str::from_utf8(h).ok())
            .and_then(|h| u8::from_str_radix(h, 16).ok());
        match (bytes[i], hex) {
            (b'%', Some(byte)) => {
                out.push(byte);
                i += 3;
            }
            (byte, _) => {
                out.push(byte);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// `.../model/{id}/invoke` or `.../model/{id}/invoke-with-response-stream`.
fn bedrock_model(url: &str) -> Option<String> {
    let (_, rest) = url.split_once("/model/")?;
    let (id, method) = rest.split_once('/')?;
    let method = method.split(['?', '#']).next().unwrap_or_default();
    matches!(method, "invoke" | "invoke-with-response-stream").then(|| percent_decode(id))
}

/// `.../publishers/anthropic/models/{id}:rawPredict` or `:streamRawPredict`.
fn vertex_model(url: &str) -> Option<String> {
    let (_, rest) = url.split_once("/publishers/anthropic/models/")?;
    let rest = rest.split(['?', '#']).next().unwrap_or_default();
    VERTEX_METHODS
        .iter()
        .find_map(|m| rest.strip_suffix(m))
        .map(percent_decode)
}

fn model_id_of(record: &Value) -> Option<&str> {
    MODEL_ID_KEYS
        .iter()
        .find_map(|k| record.get(*k).and_then(Value::as_str))
}

/// The model a platform body was sent to: from the URL, else from a `modelId` next to the
/// body or on the entry around it.
fn platform_model(url: Option<&str>, entry: Option<&Value>) -> Option<String> {
    let from_url = url.and_then(|u| bedrock_model(u).or_else(|| vertex_model(u)));
    let from_entry = || {
        let entry = entry?;
        entry
            .get("request")
            .and_then(model_id_of)
            .or_else(|| model_id_of(entry))
            .map(str::to_string)
    };
    from_url.or_else(from_entry)
}

/// Put the model id back into a platform body, so it reads as a Messages request. Other
/// bodies are left as they are.
pub fn adopt_model(body: &mut Value, url: Option<&str>, entry: Option<&Value>) {
    if !is_platform_body(body) {
        return;
    }
    let model = platform_model(url, entry).unwrap_or_else(|| UNKNOWN_MODEL.to_string());
    if let Some(obj) = body.as_object_mut() {
        obj.insert("model".to_string(), Value::String(model));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn body() -> Value {
        json!({
            "anthropic_version": "bedrock-2023-05-31",
            "max_tokens": 10,
            "messages": [{"role": "user", "content": "hi"}]
        })
    }

    fn adopted(url: Option<&str>, entry: Option<&Value>) -> Value {
        let mut b = body();
        adopt_model(&mut b, url, entry);
        b["model"].clone()
    }

    #[test]
    fn bedrock_model_comes_from_the_invoke_url() {
        let url = "https://bedrock-runtime.us-west-2.amazonaws.com/model/global.anthropic.claude-opus-5-5/invoke";
        assert!(is_platform_url(url));
        assert_eq!(adopted(Some(url), None), "global.anthropic.claude-opus-5-5");
        let streamed =
            "/model/us.anthropic.claude-haiku-4-5-20251001-v1%3A0/invoke-with-response-stream";
        assert_eq!(
            adopted(Some(streamed), None),
            "us.anthropic.claude-haiku-4-5-20251001-v1:0"
        );
        let arn = "/model/arn%3Aaws%3Abedrock%3Aus-east-1%3A123456789012%3Ainference-profile%2Fus.anthropic.claude-sonnet-5-5/invoke";
        assert_eq!(
            adopted(Some(arn), None),
            "arn:aws:bedrock:us-east-1:123456789012:inference-profile/us.anthropic.claude-sonnet-5-5"
        );
        assert!(!is_platform_url("/model/x/converse"));
    }

    #[test]
    fn vertex_model_comes_from_the_raw_predict_url() {
        let url = "https://aiplatform.googleapis.com/v1/projects/p/locations/global/publishers/anthropic/models/claude-haiku-4-5@20251001:rawPredict";
        assert!(is_platform_url(url));
        assert_eq!(adopted(Some(url), None), "claude-haiku-4-5@20251001");
        let stream = "https://us-east5-aiplatform.googleapis.com/v1/projects/p/locations/us-east5/publishers/anthropic/models/claude-sonnet-4-6:streamRawPredict?alt=sse";
        assert_eq!(adopted(Some(stream), None), "claude-sonnet-4-6");
        assert!(!is_platform_url(
            "https://aiplatform.googleapis.com/v1/projects/p/locations/global/publishers/google/models/gemini:generateContent"
        ));
    }

    #[test]
    fn sdk_call_records_carry_model_id() {
        let entry = json!({"modelId": "global.anthropic.claude-sonnet-5-5"});
        assert_eq!(
            adopted(None, Some(&entry)),
            "global.anthropic.claude-sonnet-5-5"
        );
        let nested = json!({"request": {"model_id": "eu.anthropic.claude-opus-5"}});
        assert_eq!(adopted(None, Some(&nested)), "eu.anthropic.claude-opus-5");
        assert_eq!(adopted(None, None), UNKNOWN_MODEL);
    }

    #[test]
    fn only_platform_bodies_change() {
        let mut messages =
            json!({"model": "claude-sonnet-5-5", "anthropic_version": "x", "messages": []});
        let before = messages.clone();
        adopt_model(&mut messages, Some("/model/other/invoke"), None);
        assert_eq!(messages, before);
        let mut titan = json!({"inputText": "hi"});
        adopt_model(&mut titan, Some("/model/amazon.titan/invoke"), None);
        assert!(titan.get("model").is_none());
    }

    #[test]
    fn percent_decoding_keeps_bad_escapes() {
        assert_eq!(percent_decode("a%3Ab%2"), "a:b%2");
        assert_eq!(percent_decode("%zz"), "%zz");
    }
}
