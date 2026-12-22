//! Acceptance tests: run the binary over the committed fixtures.

use std::process::Output;

use assert_cmd::cargo::cargo_bin_cmd;
use serde_json::Value;

fn run(args: &[&str]) -> Output {
    cargo_bin_cmd!("prompt-cache-lint")
        .args(args)
        .output()
        .expect("binary runs")
}

fn json_report(path: &str) -> (Value, i32) {
    let out = run(&[path, "--format", "json"]);
    let report = serde_json::from_slice(&out.stdout).expect("valid JSON report");
    (report, out.status.code().expect("exit code"))
}

fn rules(report: &Value, severity: &str) -> Vec<String> {
    report["findings"]
        .as_array()
        .expect("findings")
        .iter()
        .filter(|f| f["severity"] == severity)
        .map(|f| f["rule"].as_str().expect("rule").to_string())
        .collect()
}

#[test]
fn clean_fixtures_exit_zero() {
    let out = run(&["fixtures/clean", "--fail-on", "warning"]);
    let text = String::from_utf8_lossy(&out.stdout);
    assert_eq!(out.status.code(), Some(0), "{text}");
    assert!(text.contains("No cache breakers found."));
}

#[test]
fn each_broken_fixture_reports_its_rule_with_changed_bytes_and_cost() {
    for rule in [
        "volatile-early",
        "tool-order",
        "system-changed",
        "breakpoint-after-volatile",
    ] {
        let (report, code) = json_report(&format!("fixtures/broken/{rule}.jsonl"));
        assert_eq!(code, 1, "{rule}");
        assert_eq!(rules(&report, "error"), vec![rule.to_string()], "{rule}");
        let error = report["findings"]
            .as_array()
            .expect("findings")
            .iter()
            .find(|f| f["severity"] == "error")
            .expect("error finding");
        assert_ne!(
            error["changed"]["before"], error["changed"]["after"],
            "{rule}"
        );
        assert!(
            error["lost_tokens"].as_u64().expect("tokens") > 1000,
            "{rule}"
        );
        assert!(
            error["wasted_usd"].as_f64().expect("priced") > 0.0,
            "{rule}"
        );
    }
}

#[test]
fn broken_set_exits_non_zero_with_readable_report() {
    let out = run(&["fixtures/broken", "--no-color"]);
    let text = String::from_utf8_lossy(&out.stdout);
    assert_eq!(out.status.code(), Some(1));
    assert!(text.contains("error   tool-order"), "{text}");
    assert!(text.contains("- tore. Answer in at most four"), "{text}");
    assert!(text.contains("4 error(s), 2 warning(s)"), "{text}");
    assert!(!text.contains('\x1b'), "no colour when piped");
}

#[test]
fn fail_on_controls_the_exit_code() {
    let first_request_only = "fixtures/broken/volatile-early.jsonl";
    let out = run(&["fixtures/broken", "--fail-on", "never"]);
    assert_eq!(out.status.code(), Some(0));
    let dir = tempfile::tempdir().expect("tempdir");
    let path = dir.path().join("one.jsonl");
    let first = std::fs::read_to_string(first_request_only).expect("fixture");
    std::fs::write(&path, first.lines().next().expect("line")).expect("write");
    let path = path.to_str().expect("utf8");
    assert_eq!(
        run(&[path]).status.code(),
        Some(0),
        "a warning alone passes"
    );
    assert_eq!(run(&[path, "--fail-on", "warning"]).status.code(), Some(1));
}

#[test]
fn unreadable_input_exits_two() {
    let out = run(&["does-not-exist.json"]);
    assert_eq!(out.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&out.stderr).contains("does-not-exist.json"));
}

#[test]
fn custom_price_table_is_used() {
    let dir = tempfile::tempdir().expect("tempdir");
    let path = dir.path().join("prices.json");
    std::fs::write(
        &path,
        r#"{"version":"custom-1","source":"test","models":[]}"#,
    )
    .expect("write");
    let out = run(&[
        "fixtures/broken/tool-order.jsonl",
        "--format",
        "json",
        "--prices",
        path.to_str().expect("utf8"),
    ]);
    let report: Value = serde_json::from_slice(&out.stdout).expect("json");
    assert_eq!(report["prices"]["version"], "custom-1");
    assert_eq!(report["totals"]["unpriced_models"][0], "claude-sonnet-5-5");
}

#[test]
fn change_below_minimum_cacheable_length_loses_no_tokens() {
    let (report, code) = json_report("fixtures/short/system-changed.jsonl");
    assert_eq!(code, 1);
    assert_eq!(rules(&report, "error"), vec!["system-changed".to_string()]);
    assert_eq!(report["totals"]["lost_tokens"], 0);
    assert_eq!(report["totals"]["wasted_usd"], 0.0);
    assert_eq!(report["findings"][0]["lost_tokens"], 0);
    assert!(
        report["findings"][0]["message"]
            .as_str()
            .expect("message")
            .contains("512-token minimum")
    );
}

#[test]
fn one_hour_breakpoint_miss_is_priced_at_the_one_hour_write() {
    let (five, _) = json_report("fixtures/broken/system-changed.jsonl");
    let (hour, code) = json_report("fixtures/one-hour/system-changed.jsonl");
    assert_eq!(code, 1);
    assert_eq!(rules(&hour, "error"), vec!["system-changed".to_string()]);
    let (f5, f1) = (&five["findings"][0], &hour["findings"][0]);
    assert_eq!(f1["lost_tokens"], f5["lost_tokens"]);
    let tokens = f1["lost_tokens"].as_f64().expect("tokens");
    let usd = |f: &Value| f["wasted_usd"].as_f64().expect("priced");
    // claude-sonnet-5-5: 1-hour write 4.00, 5-minute write 2.50, read 0.10 per million.
    let expected = |write: f64| (tokens * (write - 0.1)).round() / 1e6;
    assert!((usd(f1) - expected(4.0)).abs() < 1e-9, "{}", usd(f1));
    assert!((usd(f5) - expected(2.5)).abs() < 1e-9, "{}", usd(f5));
}

#[test]
fn openai_responses_instructions_change_is_system_changed() {
    let (report, code) = json_report("fixtures/responses/system-changed.jsonl");
    assert_eq!(code, 1);
    assert_eq!(rules(&report, "error"), vec!["system-changed".to_string()]);
    let f = &report["findings"][0];
    assert_eq!(f["location"], "instructions");
    assert_eq!(f["changed"]["before"], "four");
    assert_eq!(f["changed"]["after"], "three");
    assert!(f["lost_tokens"].as_u64().expect("tokens") > 1000);
    let total = report["totals"]["wasted_usd"].as_f64().expect("total");
    assert!(total.is_sign_positive(), "no negative zero: {total}");
}

#[test]
fn bedrock_invoke_calls_price_like_the_claude_api() {
    let (direct, _) = json_report("fixtures/broken/system-changed.jsonl");
    let (bedrock, code) = json_report("fixtures/bedrock/system-changed.jsonl");
    assert_eq!(code, 1);
    assert_eq!(rules(&bedrock, "error"), vec!["system-changed".to_string()]);
    let (d, b) = (&direct["findings"][0], &bedrock["findings"][0]);
    assert_eq!(b["model"], "global.anthropic.claude-sonnet-5-5");
    assert_eq!(b["changed"], d["changed"]);
    assert_eq!(b["lost_tokens"], d["lost_tokens"]);
    assert!(b["wasted_usd"].as_f64().is_some_and(|usd| usd > 0.0));
    assert_eq!(b["wasted_usd"], d["wasted_usd"]);
}

#[test]
fn vertex_raw_predict_calls_price_through_the_at_alias() {
    let (report, code) = json_report("fixtures/vertex/system-changed.jsonl");
    assert_eq!(code, 1);
    assert_eq!(rules(&report, "error"), vec!["system-changed".to_string()]);
    let f = &report["findings"][0];
    assert_eq!(f["model"], "claude-haiku-4-5@20251001");
    let tokens = f["lost_tokens"].as_f64().expect("tokens");
    // Above Haiku 4.5's 4,096-token minimum, priced at its 1.25 write and 0.10 read.
    assert!(tokens > 4096.0, "{tokens}");
    let expected = (tokens * (1.25 - 0.1)).round() / 1e6;
    let usd = f["wasted_usd"].as_f64().expect("priced");
    assert!((usd - expected).abs() < 1e-9, "{usd}");
}

#[test]
fn config_file_accepts_a_known_date_in_the_prompt() {
    let fixture = "fixtures/accepted/docs-date.jsonl";
    let out = run(&[fixture, "--fail-on", "warning"]);
    assert_eq!(out.status.code(), Some(1), "warns without the config");

    let config = "fixtures/accepted/.thrift.toml";
    let out = run(&[fixture, "--fail-on", "warning", "--config", config]);
    let text = String::from_utf8_lossy(&out.stdout);
    assert_eq!(out.status.code(), Some(0), "{text}");
    assert!(text.contains("No cache breakers found."), "{text}");
    assert!(
        text.contains("1 finding(s) accepted in the config file"),
        "{text}"
    );

    let out = run(&[fixture, "--format", "json", "--config", config]);
    let report: Value = serde_json::from_slice(&out.stdout).expect("json");
    assert_eq!(report["findings"], serde_json::json!([]));
    assert_eq!(report["totals"]["suppressed"], 1);
}

#[test]
fn config_file_is_found_in_the_current_directory() {
    let out = cargo_bin_cmd!("prompt-cache-lint")
        .current_dir("fixtures/accepted")
        .args(["docs-date.jsonl", "--fail-on", "warning"])
        .output()
        .expect("binary runs");
    assert_eq!(out.status.code(), Some(0));
}

#[test]
fn config_only_silences_its_own_rule() {
    let out = run(&[
        "fixtures/broken/system-changed.jsonl",
        "--config",
        "fixtures/accepted/.thrift.toml",
    ]);
    assert_eq!(out.status.code(), Some(1));
}

#[test]
fn bad_config_file_exits_two() {
    let dir = tempfile::tempdir().expect("tempdir");
    let path = dir.path().join(".thrift.toml");
    std::fs::write(&path, "[[ignore]]\nrule = \"volatile\"\n").expect("write");
    let out = run(&["fixtures/clean", "--config", path.to_str().expect("utf8")]);
    assert_eq!(out.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&out.stderr).contains("unknown rule \"volatile\""));
    let missing = dir.path().join("missing.toml");
    let out = run(&[
        "fixtures/clean",
        "--config",
        missing.to_str().expect("utf8"),
    ]);
    assert_eq!(out.status.code(), Some(2));
}

/// Findings without what depends on the file layout (ids, positions), in a stable order.
fn comparable(report: &Value) -> Vec<Value> {
    let mut out: Vec<Value> = report["findings"]
        .as_array()
        .expect("findings")
        .iter()
        .map(|f| {
            let mut f = f.clone();
            let obj = f.as_object_mut().expect("finding object");
            for key in ["request", "previous", "line", "column"] {
                obj.remove(key);
            }
            f
        })
        .collect();
    out.sort_by_key(Value::to_string);
    out
}

#[test]
fn group_by_pairs_interleaved_conversations_like_split_files() {
    let interleaved = "fixtures/interleaved/sessions.jsonl";
    let out = run(&[
        interleaved,
        "--group-by",
        "/metadata/user_id",
        "--format",
        "json",
    ]);
    let grouped: Value = serde_json::from_slice(&out.stdout).expect("valid JSON report");
    assert_eq!(out.status.code(), Some(1));
    let (split, split_code) = json_report("fixtures/split");
    assert_eq!(split_code, 1);
    assert_eq!(comparable(&grouped), comparable(&split));
    assert_eq!(grouped["totals"], split["totals"]);
    assert_eq!(
        (grouped["requests"].clone(), grouped["pairs"].clone()),
        (5.into(), 3.into())
    );
    assert_eq!(rules(&grouped, "error"), vec!["system-changed"]);
    let f = &grouped["findings"][0];
    assert_eq!(f["request"], format!("{interleaved}#4"));
    assert_eq!(f["previous"], format!("{interleaved}#2"));

    // In file order, each request is compared with the other customer's.
    let (ungrouped, _) = json_report(interleaved);
    assert_eq!(rules(&ungrouped, "error").len(), 4);
}

#[test]
fn group_by_rejects_what_is_not_a_json_pointer() {
    let out = run(&["fixtures/interleaved", "--group-by", "metadata.user_id"]);
    assert_eq!(out.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&out.stderr).contains("JSON Pointer"));
}

#[test]
fn requests_per_day_projects_the_monthly_waste() {
    let path = "fixtures/broken/system-changed.jsonl";
    let (plain, _) = json_report(path);
    assert!(plain["totals"].get("projection").is_none());

    let out = run(&[path, "--format", "json", "--requests-per-day", "5000"]);
    let report: Value = serde_json::from_slice(&out.stdout).expect("valid JSON report");
    let totals = &report["totals"];
    let projection = &totals["projection"];
    let requests = report["requests"].as_f64().expect("requests");
    let wasted = totals["wasted_usd"].as_f64().expect("wasted_usd");
    assert!(wasted > 0.0);
    let expected = (wasted / requests * 5000.0 * 30.0 * 100.0).round() / 100.0;
    assert_eq!(projection["monthly_wasted_usd"].as_f64(), Some(expected));
    assert_eq!(projection["requests_per_day"], 5000);
    assert_eq!(projection["days_per_month"], 30);
    assert_eq!(
        projection["formula"],
        "wasted_usd / requests * requests_per_day * 30"
    );

    let out = run(&[path, "--no-color", "--requests-per-day", "5000"]);
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(
        text.contains(&format!("Projected: est. ${expected:.2}")),
        "{text}"
    );
    assert!(
        text.contains("requests read * 5000 requests a day * 30 days"),
        "{text}"
    );
}

#[test]
fn requests_per_day_must_be_a_positive_whole_number() {
    for bad in ["0", "-3", "1.5", "many"] {
        let out = run(&["fixtures/clean", "--requests-per-day", bad]);
        assert_eq!(out.status.code(), Some(2), "{bad}");
    }
}

#[test]
fn real_tapes_pair_in_recording_order_and_find_nothing() {
    // Recorded by llm-replay-proxy from its fake LLM: three unrelated prompts, no system.
    let (report, code) = json_report("fixtures/tapes");
    assert_eq!(code, 0, "{report}");
    assert_eq!(report["requests"], 3);
    assert_eq!(report["pairs"], 2);
    assert_eq!(report["findings"], serde_json::json!([]));
}

/// A single-exchange tape around one line of a JSON Lines fixture.
fn tape_of(body: &str, recorded_at: &str) -> String {
    format!(
        r#"{{"version":1,"sequence":1,"recorded_at":"{recorded_at}",
        "request":{{"method":"POST","path":"/v1/messages","body":{body}}},
        "response":{{"status":200,"latency_ms":1.0}}}}"#
    )
}

#[test]
fn a_tape_directory_is_one_recording_ordered_by_time_not_name() {
    let log = std::fs::read_to_string("fixtures/broken/system-changed.jsonl").expect("fixture");
    let bodies: Vec<&str> = log.lines().filter(|l| !l.trim().is_empty()).collect();
    let dir = tempfile::tempdir().expect("tempdir");
    let first = dir.path().join("post-v1-messages-ffff0000.json");
    let second = dir.path().join("post-v1-messages-0000ffff.json");
    std::fs::write(&first, tape_of(bodies[0], "2026-12-01T12:00:00Z")).expect("write");
    std::fs::write(&second, tape_of(bodies[1], "2026-12-01T12:00:00.5Z")).expect("write");

    let (report, code) = json_report(dir.path().to_str().expect("utf8"));
    assert_eq!(code, 1, "{report}");
    assert_eq!(report["pairs"], 1);
    let finding = &report["findings"][0];
    assert_eq!(finding["rule"], "system-changed");
    let id = |path: &std::path::Path| format!("{}#1", path.display());
    assert_eq!(finding["previous"], id(&first));
    assert_eq!(finding["request"], id(&second));
}
