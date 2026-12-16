//! Thin transport layer: parse arguments, run the lint use case, print, choose the exit code.

use std::io::IsTerminal;
use std::path::PathBuf;
use std::process::ExitCode;

use clap::{Parser, ValueEnum};

use crate::adapters::readers::files::FileSource;
use crate::adapters::{config, prices, render};
use crate::application::lint::{Report, lint};
use crate::application::ports::RequestSource;
use crate::domain::finding::Severity;
use crate::domain::request::Provider;

/// Exit code when findings reach the `--fail-on` level.
pub const EXIT_FINDINGS: u8 = 1;
/// Exit code for unreadable input, a bad price table or a bad config file (clap also uses 2 for bad flags).
pub const EXIT_INPUT: u8 = 2;

#[derive(Debug, Clone, Copy, ValueEnum)]
enum Format {
    Text,
    Json,
    /// SARIF 2.1.0, for GitHub code scanning.
    Sarif,
    /// One self-contained HTML page, to open in a browser or keep as a CI artifact.
    Html,
}

#[derive(Debug, Clone, Copy, ValueEnum)]
enum FailOn {
    /// Fail when the cache was broken between two recorded requests.
    Error,
    /// Also fail on volatile content that is likely to break the cache.
    Warning,
    /// Always exit zero.
    Never,
}

#[derive(Debug, Clone, Copy, ValueEnum)]
enum ProviderArg {
    Auto,
    Anthropic,
    Openai,
}

/// Find what breaks your prompt cache in recorded requests, and estimate what it costs.
#[derive(Debug, Parser)]
#[command(name = "prompt-cache-lint", version, about)]
struct Cli {
    /// Request logs or tapes: .json, .jsonl or .ndjson files, or directories of them.
    #[arg(required = true)]
    paths: Vec<PathBuf>,
    /// Report format.
    #[arg(long, value_enum, default_value_t = Format::Text)]
    format: Format,
    /// Lowest severity that makes the exit code non-zero.
    #[arg(long, value_enum, default_value_t = FailOn::Error)]
    fail_on: FailOn,
    /// Config file with accepted findings [default: .thrift.toml in the current directory,
    /// when present].
    #[arg(long)]
    config: Option<PathBuf>,
    /// Price table JSON to use instead of the built-in one.
    #[arg(long)]
    prices: Option<PathBuf>,
    /// API family of the requests; `auto` detects it per request.
    #[arg(long, value_enum, default_value_t = ProviderArg::Auto)]
    provider: ProviderArg,
    /// JSON Pointer to a conversation key, such as `/metadata/user_id`. Requests are then
    /// compared only with earlier requests that have the same key value, so interleaved
    /// conversations in one log are paired correctly. Looked up in the request body first,
    /// then in the log entry around it.
    #[arg(long, value_name = "JSON-POINTER", value_parser = json_pointer)]
    group_by: Option<String>,
    /// Requests your application sends per day. Adds the projected monthly waste to the
    /// totals: the waste per recorded request, times this number, times 30 days.
    #[arg(long, value_name = "N", value_parser = clap::value_parser!(u64).range(1..))]
    requests_per_day: Option<u64>,
    /// Never colour the text report.
    #[arg(long)]
    no_color: bool,
}

/// A JSON Pointer (RFC 6901) is empty or starts with `/`; `~` only escapes `0` or `1`.
fn json_pointer(s: &str) -> Result<String, String> {
    let bad_escape = s
        .match_indices('~')
        .any(|(i, _)| !matches!(s.as_bytes().get(i + 1), Some(b'0' | b'1')));
    if !s.starts_with('/') || bad_escape {
        return Err("expected a JSON Pointer such as /metadata/user_id".to_string());
    }
    Ok(s.to_string())
}

fn exit_code(report: &Report, fail_on: FailOn) -> u8 {
    let threshold = match fail_on {
        FailOn::Error => Severity::Error,
        FailOn::Warning => Severity::Warning,
        FailOn::Never => return 0,
    };
    if report.worst().is_some_and(|w| w >= threshold) {
        EXIT_FINDINGS
    } else {
        0
    }
}

fn run(cli: Cli) -> Result<u8, String> {
    let table = match &cli.prices {
        Some(p) => prices::from_file(p).map_err(|e| e.to_string())?,
        None => prices::builtin(),
    };
    let cwd = std::env::current_dir().map_err(|e| format!("cannot read current directory: {e}"))?;
    let suppressions = config::load(cli.config.as_deref(), &cwd).map_err(|e| e.to_string())?;
    let provider = match cli.provider {
        ProviderArg::Auto => None,
        ProviderArg::Anthropic => Some(Provider::Anthropic),
        ProviderArg::Openai => Some(Provider::Openai),
    };
    let streams = FileSource {
        paths: cli.paths,
        provider,
        group_by: cli.group_by,
    }
    .load()
    .map_err(|e| e.to_string())?;
    let mut report = lint(&streams, &table, &suppressions);
    if let Some(per_day) = cli.requests_per_day {
        report.project_monthly(per_day);
    }
    let color =
        !cli.no_color && std::env::var_os("NO_COLOR").is_none() && std::io::stdout().is_terminal();
    let text = match cli.format {
        Format::Text => render::terminal::render(&report, color),
        Format::Json => render::json::render(&report),
        Format::Sarif => render::sarif::render(&report, &cwd),
        Format::Html => render::html::render(&report),
    };
    print!("{text}");
    Ok(exit_code(&report, cli.fail_on))
}

/// Entry point used by `main`.
pub fn main() -> ExitCode {
    match run(Cli::parse()) {
        Ok(code) => ExitCode::from(code),
        Err(message) => {
            eprintln!("prompt-cache-lint: {message}");
            ExitCode::from(EXIT_INPUT)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::json_pointer;

    #[test]
    fn group_by_takes_only_json_pointers() {
        assert!(json_pointer("/metadata/user_id").is_ok());
        assert!(json_pointer("/a~1b/c~0d").is_ok());
        assert!(json_pointer("metadata.user_id").is_err());
        assert!(json_pointer("").is_err());
        assert!(json_pointer("/a~2").is_err());
        assert!(json_pointer("/a~").is_err());
    }
}
