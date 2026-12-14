//! Thrift in the browser: the same readers, rules, price table and terminal report as the
//! CLI, compiled to WebAssembly. Nothing leaves the page; there is no network access.
//!
//! The page calls a small C-style interface so no JavaScript glue generator is needed:
//!
//! 1. `thrift_alloc(len)` returns a buffer; the page writes the UTF-8 input into it.
//! 2. `thrift_lint(ptr, len, provider)` lints it, frees the input buffer, and returns the
//!    length of a JSON result held inside the module.
//! 3. `thrift_output()` returns a pointer to that result; the page copies it out.

use std::cell::RefCell;

use prompt_cache_lint::adapters::readers::text::TextSource;
use prompt_cache_lint::adapters::{prices, render};
use prompt_cache_lint::application::lint::lint;
use prompt_cache_lint::application::ports::RequestSource;
use prompt_cache_lint::domain::request::Provider;
use serde_json::json;

/// Largest input the playground accepts, in bytes.
pub const MAX_INPUT_BYTES: usize = 1_000_000;

/// Name given to the pasted stream; request ids read `pasted#1`, `pasted#2`, ...
const STREAM: &str = "pasted";

/// Provider codes passed by the page: 0 detects per request.
pub fn provider_from_code(code: u32) -> Option<Provider> {
    match code {
        1 => Some(Provider::Anthropic),
        2 => Some(Provider::Openai),
        _ => None,
    }
}

/// Lint pasted requests. Returns `{"report": {...}, "text": "..."}` with the JSON report and
/// the plain terminal report, or `{"error": "..."}` with a readable message.
pub fn lint_text(text: &str, provider: Option<Provider>) -> String {
    let result = if text.len() > MAX_INPUT_BYTES {
        json!({ "error": format!(
            "input is {} bytes; the playground takes up to {MAX_INPUT_BYTES} bytes. Use the CLI for larger logs.",
            text.len()
        ) })
    } else if text.trim().is_empty() {
        json!({ "error": "paste at least two requests: JSON Lines, a JSON array or a tape" })
    } else {
        let source = TextSource {
            name: STREAM,
            text,
            provider,
            group_by: None,
        };
        match source.load() {
            Ok(streams) => {
                let report = lint(&streams, &prices::builtin(), &[]);
                json!({ "report": report, "text": render::terminal::render(&report, false) })
            }
            Err(e) => json!({ "error": e.to_string() }),
        }
    };
    result.to_string()
}

thread_local! {
    static OUTPUT: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
}

/// Allocate `len` bytes for the page to write its input into.
#[unsafe(no_mangle)]
pub extern "C" fn thrift_alloc(len: usize) -> *mut u8 {
    let mut buffer = Vec::<u8>::with_capacity(len);
    let ptr = buffer.as_mut_ptr();
    std::mem::forget(buffer);
    ptr
}

/// Lint the `len` bytes at `ptr`, free them, and return the length of the result.
///
/// # Safety
///
/// `ptr` must come from `thrift_alloc(len)` with the same `len`, hold `len` initialised
/// bytes, and not be used again.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn thrift_lint(ptr: *mut u8, len: usize, provider: u32) -> usize {
    // SAFETY: the caller guarantees `ptr` is a `thrift_alloc(len)` buffer with `len`
    // initialised bytes that it hands back to us; rebuilding the Vec frees it on drop.
    let input = unsafe { Vec::from_raw_parts(ptr, len, len) };
    let out = match std::str::from_utf8(&input) {
        Ok(text) => lint_text(text, provider_from_code(provider)),
        Err(_) => json!({ "error": "input is not valid UTF-8" }).to_string(),
    };
    OUTPUT.with(|o| {
        *o.borrow_mut() = out.into_bytes();
        o.borrow().len()
    })
}

/// Pointer to the result of the last `thrift_lint` call; valid until the next call.
#[unsafe(no_mangle)]
pub extern "C" fn thrift_output() -> *const u8 {
    OUTPUT.with(|o| o.borrow().as_ptr())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    fn fixture(path: &str) -> String {
        std::fs::read_to_string(format!("{}/../fixtures/{path}", env!("CARGO_MANIFEST_DIR")))
            .expect("fixture")
    }

    fn parsed(out: &str) -> Value {
        serde_json::from_str(out).expect("result is JSON")
    }

    #[test]
    fn lints_a_broken_fixture_with_cost_and_text_report() {
        let out = parsed(&lint_text(&fixture("broken/tool-order.jsonl"), None));
        let finding = &out["report"]["findings"][0];
        assert_eq!(finding["rule"], "tool-order");
        assert_eq!(finding["request"], "pasted#2");
        assert!(finding["changed"]["before"].as_str().is_some());
        assert!(finding["wasted_usd"].as_f64().unwrap_or_default() > 0.0);
        assert!(
            out["text"]
                .as_str()
                .unwrap_or_default()
                .contains("tool-order")
        );
    }

    #[test]
    fn lints_and_prices_a_bedrock_log() {
        let out = parsed(&lint_text(&fixture("bedrock/system-changed.jsonl"), None));
        let finding = &out["report"]["findings"][0];
        assert_eq!(finding["rule"], "system-changed");
        assert_eq!(finding["model"], "global.anthropic.claude-sonnet-5-5");
        assert!(finding["wasted_usd"].as_f64().unwrap_or_default() > 0.0);
    }

    #[test]
    fn clean_fixture_has_no_findings() {
        let out = parsed(&lint_text(
            &fixture("clean/anthropic-conversation.jsonl"),
            None,
        ));
        assert_eq!(out["report"]["findings"].as_array().map(Vec::len), Some(0));
    }

    #[test]
    fn errors_are_readable() {
        let bad = parsed(&lint_text("{\"model\": ", None));
        assert!(bad["error"].as_str().unwrap_or_default().contains("pasted"));
        let empty = parsed(&lint_text("  \n", None));
        assert!(
            empty["error"]
                .as_str()
                .unwrap_or_default()
                .contains("paste")
        );
        let big = "x".repeat(MAX_INPUT_BYTES + 1);
        let too_big = parsed(&lint_text(&big, None));
        assert!(
            too_big["error"]
                .as_str()
                .unwrap_or_default()
                .contains("CLI")
        );
    }

    #[test]
    fn forced_provider_codes() {
        assert_eq!(provider_from_code(0), None);
        assert_eq!(provider_from_code(1), Some(Provider::Anthropic));
        assert_eq!(provider_from_code(2), Some(Provider::Openai));
    }

    #[test]
    fn interface_round_trip() {
        let input = fixture("broken/system-changed.jsonl").into_bytes();
        let ptr = thrift_alloc(input.len());
        // SAFETY: `ptr` has room for `input.len()` bytes and is handed to `thrift_lint`.
        let len = unsafe {
            std::ptr::copy_nonoverlapping(input.as_ptr(), ptr, input.len());
            thrift_lint(ptr, input.len(), 0)
        };
        // SAFETY: `thrift_output` points at `len` bytes until the next call.
        let out = unsafe { std::slice::from_raw_parts(thrift_output(), len) };
        let out = parsed(std::str::from_utf8(out).expect("utf-8"));
        assert_eq!(out["report"]["findings"][0]["rule"], "system-changed");
    }
}
