//! `--format html`: one self-contained page per run.

use std::process::Output;

use assert_cmd::cargo::cargo_bin_cmd;

fn run(args: &[&str]) -> Output {
    cargo_bin_cmd!("prompt-cache-lint")
        .args(args)
        .output()
        .expect("binary runs")
}

fn page(args: &[&str]) -> (String, i32) {
    let out = run(args);
    let html = String::from_utf8(out.stdout).expect("utf8 page");
    (html, out.status.code().expect("exit code"))
}

#[test]
fn broken_set_gives_a_page_with_every_finding_and_its_bytes() {
    let (html, code) = page(&["fixtures/broken", "--format", "html"]);
    assert_eq!(code, 1, "the exit code does not depend on the format");
    assert!(html.starts_with("<!doctype html>"));
    assert!(html.trim_end().ends_with("</html>"));
    for rule in [
        "volatile-early",
        "tool-order",
        "system-changed",
        "breakpoint-after-volatile",
    ] {
        assert!(html.contains(&format!("<code>{rule}</code>")), "{rule} row");
    }
    assert!(html.contains("<code data-lang=\"diff\">"));
    assert!(html.contains("class=\"state fail\""));
    assert!(html.contains("<table class=\"data\""));
    assert!(html.contains("<pre class=\"json\">"));
}

#[test]
fn page_needs_nothing_but_its_fonts() {
    let (html, _) = page(&["fixtures/broken", "--format", "html", "--fail-on", "never"]);
    assert!(!html.contains("<link rel=\"stylesheet\""));
    assert!(!html.contains("<script src="));
    assert!(html.contains("<style>") && html.contains("window.ink"));
}

#[test]
fn clean_set_says_so() {
    let (html, code) = page(&["fixtures/clean", "--format", "html"]);
    assert_eq!(code, 0);
    assert!(html.contains("No cache breakers found"));
    assert!(!html.contains("id=\"findings\""));
}

#[test]
fn projection_is_shown_with_its_formula() {
    let (html, _) = page(&[
        "fixtures/broken",
        "--format",
        "html",
        "--fail-on",
        "never",
        "--requests-per-day",
        "10000",
    ]);
    assert!(html.contains("per month at 10,000 requests a day"));
    assert!(html.contains("&times; 30 days"));
}

#[test]
fn recorded_markup_is_escaped() {
    let dir = tempfile::tempdir().expect("tempdir");
    let path = dir.path().join("markup.jsonl");
    let request = |system: &str| {
        serde_json::json!({
            "model": "claude-sonnet-5-5",
            "max_tokens": 64,
            "system": [{"type": "text", "text": system, "cache_control": {"type": "ephemeral"}}],
            "messages": [{"role": "user", "content": "hi"}],
        })
        .to_string()
    };
    let long = "You are a support agent. ".repeat(200);
    let lines = [
        request(&format!("{long}<b>v1</b>")),
        request(&format!("{long}</script><img src=x onerror=alert(1)>")),
    ];
    std::fs::write(&path, lines.join("\n")).expect("write");
    let (html, code) = page(&[path.to_str().expect("utf8"), "--format", "html"]);
    assert_eq!(code, 1, "{html}");
    assert!(!html.contains("<img src=x"));
    assert!(html.contains("/script&gt;&lt;img src=x onerror=alert(1)"));
    assert_eq!(
        html.matches("</script>").count(),
        2,
        "only the page's own scripts"
    );
}
