//! SARIF 2.1.0 log, for GitHub code scanning and other SARIF viewers.

use std::path::Path;

use serde_json::{Value, json};

use crate::application::lint::Report;
use crate::domain::finding::{Finding, RuleId, Severity};

const SCHEMA: &str = "https://json.schemastore.org/sarif-2.1.0.json";
const HOME: &str = "https://github.com/issamYahiaoui/prompt-cache-lint";

/// Short and full description of a rule, as code scanning shows them beside each result.
fn describe(rule: RuleId) -> (&'static str, &'static str) {
    match rule {
        RuleId::VolatileEarly => (
            "Volatile value early in the prompt",
            "A timestamp, date, UUID, epoch or request id in the tools or system prompt of a \
             request that relies on automatic prefix caching. Every new value changes the prefix, \
             so nothing after it is read from cache. Move the value to the end of the prompt.",
        ),
        RuleId::BreakpointAfterVolatile => (
            "Cache breakpoint after a volatile value",
            "A timestamp, date, UUID, epoch or request id sits before the last cache_control \
             breakpoint, so the cached prefix changes whenever the value does. Move the value \
             after the breakpoint.",
        ),
        RuleId::ToolOrder => (
            "Tools sent in a different order",
            "The same tools were sent in a different order than in the previous request. Tools \
             come first in the prompt, so the whole cached prefix is lost. Sort tools before \
             sending them.",
        ),
        RuleId::SystemChanged => (
            "System prompt changed between calls",
            "The system prompt was edited between consecutive calls for the same model, so the \
             cached prefix after the change is lost. Keep the system prompt stable and put \
             per-call details in the messages.",
        ),
        RuleId::PrefixChanged => (
            "Cached prefix changed",
            "Something else inside the cached prefix changed between consecutive calls. This \
             rule accounts for every lost token that no other rule explains.",
        ),
    }
}

/// `RuleId::ALL` order, so a result's `ruleIndex` is its rule's position.
fn rule_index(rule: RuleId) -> usize {
    RuleId::ALL.iter().position(|&r| r == rule).unwrap_or(0)
}

fn rules() -> Vec<Value> {
    RuleId::ALL
        .iter()
        .map(|&rule| {
            let (short, full) = describe(rule);
            let level = match rule {
                RuleId::PrefixChanged => "warning",
                _ => "error",
            };
            json!({
                "id": rule.as_str(),
                "name": rule.as_str(),
                "shortDescription": { "text": short },
                "fullDescription": { "text": full },
                "help": { "text": full },
                "helpUri": format!("{HOME}#what-it-finds"),
                "defaultConfiguration": { "level": level },
                "properties": { "tags": ["prompt-caching", "cost"], "precision": "high" }
            })
        })
        .collect()
}

/// Percent-encode a path for a URI reference, keeping `/` and unreserved characters.
fn encode(path: &str) -> String {
    let mut out = String::with_capacity(path.len());
    for b in path.bytes() {
        if b.is_ascii_alphanumeric() || b"-._~/".contains(&b) {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// A file path as a SARIF artifact URI: relative stays relative, absolute becomes `file://`.
fn file_uri(path: &str) -> String {
    let path = path.replace('\\', "/");
    let path = path.strip_prefix("./").unwrap_or(&path);
    if path.starts_with('/') {
        format!("file://{}", encode(path))
    } else {
        encode(path)
    }
}

/// The file part of a request id (`file#entry`).
fn file_of(request: &str) -> &str {
    request.rsplit_once('#').map_or(request, |(file, _)| file)
}

fn message(f: &Finding) -> String {
    let mut text = format!("{}: {}.", f.location, f.message.trim_end_matches('.'));
    if let Some(c) = &f.changed {
        text.push_str(&format!(
            " Changed at byte {}: {:?} became {:?}.",
            c.offset, c.before, c.after
        ));
    }
    if f.lost_tokens > 0 {
        let cost = f
            .wasted_usd
            .map(|usd| format!(", about ${usd:.4}"))
            .unwrap_or_default();
        text.push_str(&format!(
            " About {} cached tokens lost{cost}.",
            f.lost_tokens
        ));
    }
    text
}

fn result(f: &Finding) -> Value {
    let level = match f.severity {
        Severity::Error => "error",
        Severity::Warning => "warning",
    };
    let line = f.position.line;
    let column = f.position.column;
    json!({
        "ruleId": f.rule.as_str(),
        "ruleIndex": rule_index(f.rule),
        "level": level,
        "message": { "text": message(f) },
        "locations": [{
            "physicalLocation": {
                "artifactLocation": { "uri": file_uri(file_of(&f.request)) },
                "region": {
                    "startLine": line,
                    "startColumn": column,
                    "endLine": line,
                    "endColumn": column + 1
                }
            },
            "logicalLocations": [{ "name": f.location, "fullyQualifiedName": f.request }]
        }],
        "properties": f
    })
}

/// SARIF log with one run. `cwd` lets viewers turn absolute paths into repository paths.
pub fn render(report: &Report, cwd: &Path) -> String {
    let cwd = file_uri(&cwd.display().to_string());
    let log = json!({
        "$schema": SCHEMA,
        "version": "2.1.0",
        "runs": [{
            "tool": {
                "driver": {
                    "name": "prompt-cache-lint",
                    "semanticVersion": report.version,
                    "informationUri": HOME,
                    "rules": rules()
                }
            },
            "invocations": [{
                "executionSuccessful": true,
                "workingDirectory": { "uri": format!("{}/", cwd.trim_end_matches('/')) }
            }],
            "results": report.findings.iter().map(result).collect::<Vec<_>>(),
            "properties": { "prices": report.prices, "totals": report.totals }
        }]
    });
    // The log holds only strings, numbers and lists, so serialisation cannot fail.
    serde_json::to_string_pretty(&log).expect("log serialises") + "\n"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths_become_uri_references() {
        assert_eq!(file_uri("fixtures/a b.jsonl"), "fixtures/a%20b.jsonl");
        assert_eq!(file_uri("./logs/x#1.json"), "logs/x%231.json");
        assert_eq!(file_uri("/srv/run/é.json"), "file:///srv/run/%C3%A9.json");
        assert_eq!(file_uri("logs\\win.json"), "logs/win.json");
    }

    #[test]
    fn request_ids_split_on_the_last_hash() {
        assert_eq!(file_of("logs/a#b.jsonl#12"), "logs/a#b.jsonl");
        assert_eq!(file_of("pasted"), "pasted");
    }

    #[test]
    fn every_rule_has_an_index() {
        for (i, rule) in RuleId::ALL.iter().enumerate() {
            assert_eq!(rule_index(*rule), i);
        }
    }
}
