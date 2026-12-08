//! `make bench`: requests linted per second over a synthetic corpus.
//!
//! The corpus is built in memory (no disk I/O in the timed loop): 50 conversations of
//! 20 growing turns each on a 5 KB system prompt with four tools, and one tool reorder
//! and one timestamp change per conversation so every rule runs. Each measured run
//! parses the JSON Lines text and lints it. 5 warm-up runs, then 30 measured runs on
//! `std::time::Instant` (monotonic). Raw results go to `bench/results.json`.

use std::process::Command;
use std::time::Instant;

use prompt_cache_lint::adapters::prices;
use prompt_cache_lint::adapters::readers::{body, records};
use prompt_cache_lint::application::lint::lint;
use prompt_cache_lint::application::ports::RequestStream;
use serde_json::{Value, json};

const CONVERSATIONS: usize = 50;
const TURNS: usize = 20;
const WARMUP: usize = 5;
const RUNS: usize = 30;

fn corpus() -> String {
    let system = "You help customers of a hardware store. Cite the policy section. ".repeat(80);
    let tool = |name: &str| json!({"name": name, "description": format!("{name} tool"), "input_schema": {"type": "object"}});
    let mut lines = Vec::with_capacity(CONVERSATIONS * TURNS);
    for c in 0..CONVERSATIONS {
        let mut messages: Vec<Value> = Vec::new();
        for t in 0..TURNS {
            messages
                .push(json!({"role": "user", "content": format!("conversation {c} question {t}")}));
            let mut tools = vec![
                tool("lookup"),
                tool("stock"),
                tool("escalate"),
                tool("refund"),
            ];
            if t == TURNS / 2 {
                tools.swap(0, 1);
            }
            let stamp = if t == TURNS - 1 {
                "2026-11-30T10:05:00Z"
            } else {
                "2026-11-30T10:00:00Z"
            };
            let body = json!({
                "model": "claude-sonnet-5-5",
                "max_tokens": 256,
                "tools": tools,
                "system": [{"type": "text", "text": format!("{system} Now: {stamp}"), "cache_control": {"type": "ephemeral"}}],
                "messages": messages,
            });
            lines.push(body.to_string());
            messages.push(json!({"role": "assistant", "content": format!("answer {t}")}));
        }
    }
    lines.join("\n")
}

fn lint_once(text: &str, table: &prompt_cache_lint::domain::cost::PriceTable) -> usize {
    let requests = records::parse_records(text)
        .expect("corpus parses")
        .into_iter()
        .map(|r| {
            let provider = body::detect(r.url.as_deref(), &r.body);
            body::parse(format!("bench#{}", r.index), provider, r.body).expect("body parses")
        })
        .collect();
    let report = lint(
        &[RequestStream {
            name: "bench".into(),
            requests,
        }],
        table,
        &[],
    );
    report.requests
}

fn percentile(sorted: &[f64], p: f64) -> f64 {
    let rank = (p / 100.0 * (sorted.len() - 1) as f64).round() as usize;
    sorted[rank]
}

fn command_output(cmd: &str, args: &[&str]) -> String {
    Command::new(cmd)
        .args(args)
        .output()
        .ok()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .unwrap_or_default()
}

fn machine() -> String {
    let cpu = std::fs::read_to_string("/proc/cpuinfo")
        .ok()
        .and_then(|s| {
            s.lines()
                .find(|l| l.starts_with("model name"))
                .and_then(|l| l.split(':').nth(1))
                .map(|s| s.trim().to_string())
        })
        .unwrap_or_else(|| std::env::consts::ARCH.to_string());
    let cores = std::thread::available_parallelism().map_or(1, |n| n.get());
    format!("{cpu}, {cores} cores, {}", std::env::consts::OS)
}

fn main() {
    let text = corpus();
    let table = prices::builtin();
    let n = CONVERSATIONS * TURNS;
    for _ in 0..WARMUP {
        assert_eq!(lint_once(&text, &table), n);
    }
    let mut per_second: Vec<f64> = (0..RUNS)
        .map(|_| {
            let start = Instant::now();
            let linted = lint_once(&text, &table);
            linted as f64 / start.elapsed().as_secs_f64()
        })
        .collect();
    let raw = per_second.clone();
    per_second.sort_by(f64::total_cmp);
    let result = json!({
        "metric": "requests linted per second",
        "corpus": {"requests": n, "bytes": text.len(), "conversations": CONVERSATIONS, "turns": TURNS},
        "warmup_runs": WARMUP,
        "runs": RUNS,
        "p50": percentile(&per_second, 50.0).round(),
        "p95_slowest": percentile(&per_second, 5.0).round(),
        "machine": machine(),
        "commit": command_output("git", &["rev-parse", "--short", "HEAD"]),
        "date": command_output("date", &["-u", "+%Y-%m-%d"]),
        "raw_requests_per_second": raw.iter().map(|v| v.round()).collect::<Vec<_>>(),
    });
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/bench/results.json");
    std::fs::write(
        path,
        serde_json::to_string_pretty(&result).expect("json") + "\n",
    )
    .expect("write results");
    println!("{}", serde_json::to_string_pretty(&result).expect("json"));
}
