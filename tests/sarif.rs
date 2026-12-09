//! `--format sarif` against the OASIS SARIF 2.1.0 schema, committed in `tests/schemas/`
//! from https://docs.oasis-open.org/sarif/sarif/v2.1.0/errata01/os/schemas/.

use assert_cmd::cargo::cargo_bin_cmd;
use serde_json::Value;

fn sarif(paths: &[&str]) -> (Value, i32) {
    let out = cargo_bin_cmd!("prompt-cache-lint")
        .args(paths)
        .args(["--format", "sarif"])
        .output()
        .expect("binary runs");
    let log = serde_json::from_slice(&out.stdout).expect("SARIF is JSON");
    (log, out.status.code().expect("exit code"))
}

fn assert_valid(log: &Value) {
    let schema: Value =
        serde_json::from_str(include_str!("schemas/sarif-schema-2.1.0.json")).expect("schema");
    let validator = jsonschema::options()
        .should_validate_formats(true)
        .build(&schema)
        .expect("schema compiles");
    let errors: Vec<String> = validator
        .iter_errors(log)
        .map(|e| format!("{} at {}", e, e.instance_path()))
        .collect();
    assert!(errors.is_empty(), "{errors:#?}");
}

#[test]
fn broken_fixtures_give_a_valid_log_with_one_result_per_finding() {
    let (log, code) = sarif(&["fixtures/broken", "fixtures/responses"]);
    assert_valid(&log);
    assert_eq!(code, 1, "the exit code still follows --fail-on");
    let run = &log["runs"][0];
    let rules = run["tool"]["driver"]["rules"].as_array().expect("rules");
    assert_eq!(rules.len(), 5);
    let results = run["results"].as_array().expect("results");
    let totals = &run["properties"]["totals"];
    let counted = totals["errors"].as_u64().unwrap_or(0) + totals["warnings"].as_u64().unwrap_or(0);
    assert_eq!(results.len() as u64, counted);
    for r in results {
        let index = r["ruleIndex"].as_u64().expect("ruleIndex") as usize;
        assert_eq!(rules[index]["id"], r["ruleId"]);
        let uri = r["locations"][0]["physicalLocation"]["artifactLocation"]["uri"]
            .as_str()
            .expect("uri");
        assert!(
            std::path::Path::new(uri).is_file(),
            "{uri} is a repository path"
        );
    }
}

#[test]
fn each_result_points_at_the_line_of_its_request() {
    let (log, _) = sarif(&["fixtures/broken/tool-order.jsonl"]);
    let result = &log["runs"][0]["results"][0];
    assert_eq!(result["ruleId"], "tool-order");
    let request = result["properties"]["request"].as_str().expect("request");
    let entry: u64 = request
        .rsplit('#')
        .next()
        .and_then(|n| n.parse().ok())
        .expect("entry");
    let region = &result["locations"][0]["physicalLocation"]["region"];
    assert_eq!(
        region["startLine"].as_u64(),
        Some(entry),
        "one request per line"
    );
    assert_eq!(region["startColumn"], 1);
    let text = result["message"]["text"].as_str().expect("message");
    assert!(text.contains("cached tokens lost"), "{text}");
}

#[test]
fn clean_fixtures_give_a_valid_log_with_no_results() {
    let (log, code) = sarif(&["fixtures/clean"]);
    assert_valid(&log);
    assert_eq!(code, 0);
    assert_eq!(log["runs"][0]["results"], Value::Array(vec![]));
}

#[test]
fn the_schema_check_rejects_a_bad_log() {
    let (mut log, _) = sarif(&["fixtures/broken/tool-order.jsonl"]);
    log["runs"][0]["results"][0]["level"] = "fatal".into();
    let result = std::panic::catch_unwind(|| assert_valid(&log));
    assert!(result.is_err(), "an unknown level must fail validation");
}
