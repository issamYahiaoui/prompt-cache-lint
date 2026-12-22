//! Single-exchange tapes, as `llm-replay-proxy` writes them: one JSON file per request,
//! named by a hash of the request, with the time it was recorded.
//!
//! Such a file holds one request, so on its own it never pairs with another. `FileSource`
//! joins the tapes of one directory into one stream and orders them by `recorded_at`,
//! because the file names say nothing about the order the calls were made in.

use serde::Deserialize;
use serde_json::{Map, Value};

/// When a tape was recorded, in an order that compares correctly as a whole.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Stamp {
    recorded_at: String,
    sequence: u64,
}

/// The fields that make a file a single-exchange tape: the first three must be present, and
/// every other field is ignored.
#[derive(Deserialize)]
struct TapeFile {
    #[serde(rename = "version")]
    _version: u64,
    #[serde(rename = "request")]
    _request: Map<String, Value>,
    #[serde(rename = "response")]
    _response: Map<String, Value>,
    #[serde(default)]
    recorded_at: Option<String>,
    #[serde(default)]
    sequence: Option<u64>,
}

/// `Some` when the whole text is one tape: an object with `version`, a `request` object and
/// a `response` object. Logs, arrays and multi-entry recordings give `None`.
pub fn stamp(text: &str) -> Option<Stamp> {
    let tape: TapeFile = serde_json::from_str(text).ok()?;
    Some(Stamp {
        recorded_at: tape
            .recorded_at
            .as_deref()
            .map(sortable)
            .unwrap_or_default(),
        sequence: tape.sequence.unwrap_or(0),
    })
}

/// RFC 3339 UTC times with their fraction padded to nanoseconds, so that text order is
/// time order: Go trims trailing zeros, and `…52Z` would otherwise sort after `…52.1Z`.
/// A time in another form is kept as written.
fn sortable(time: &str) -> String {
    let Some(base) = time.strip_suffix('Z') else {
        return time.to_string();
    };
    let (whole, fraction) = base.split_once('.').unwrap_or((base, ""));
    if whole.len() != 19 || fraction.len() > 9 || !fraction.bytes().all(|b| b.is_ascii_digit()) {
        return time.to_string();
    }
    format!("{whole}.{fraction:0<9}Z")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tape(recorded_at: &str, sequence: u64) -> String {
        format!(
            r#"{{"version":1,"sequence":{sequence},"recorded_at":"{recorded_at}",
            "request":{{"method":"POST","path":"/v1/messages","body":{{}}}},
            "response":{{"status":200}}}}"#
        )
    }

    #[test]
    fn a_single_exchange_is_a_tape() {
        assert!(stamp(&tape("2026-12-01T12:25:52.649Z", 1)).is_some());
    }

    #[test]
    fn logs_arrays_and_bodies_are_not_tapes() {
        let body = r#"{"model":"m","messages":[]}"#;
        assert!(stamp(body).is_none());
        assert!(stamp(&format!("[{body}]")).is_none());
        assert!(stamp(&format!("{body}\n{body}")).is_none());
        assert!(stamp(r#"{"version":1,"interactions":[]}"#).is_none());
        assert!(stamp(r#"{"request":{"body":{}},"response":{}}"#).is_none());
    }

    #[test]
    fn stamps_order_by_time_whatever_the_fraction_length() {
        let order = |a: &str, b: &str| stamp(&tape(a, 1)) < stamp(&tape(b, 1));
        assert!(order("2026-12-01T12:25:52Z", "2026-12-01T12:25:52.1Z"));
        assert!(order(
            "2026-12-01T12:25:52.6Z",
            "2026-12-01T12:25:52.649000001Z"
        ));
        assert!(order("2026-12-01T12:25:52.9Z", "2026-12-01T12:25:53Z"));
    }

    #[test]
    fn same_time_orders_by_sequence() {
        let t = "2026-12-01T12:25:52Z";
        assert!(stamp(&tape(t, 1)) < stamp(&tape(t, 2)));
    }

    #[test]
    fn times_in_other_forms_are_kept_as_written() {
        assert_eq!(
            sortable("2026-12-01T12:25:52+01:00"),
            "2026-12-01T12:25:52+01:00"
        );
        assert_eq!(sortable("yesterday"), "yesterday");
        assert_eq!(
            sortable("2026-12-01T12:25:52.5Z"),
            "2026-12-01T12:25:52.500000000Z"
        );
    }
}
