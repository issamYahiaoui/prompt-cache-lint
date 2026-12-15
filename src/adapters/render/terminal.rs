//! Readable terminal report.

use std::fmt::Write;

use crate::application::lint::Report;
use crate::domain::diff::ChangedBytes;
use crate::domain::finding::{Finding, Severity};

const SHOWN_BYTES: usize = 80;

struct Style {
    color: bool,
}

impl Style {
    fn paint(&self, code: &str, text: &str) -> String {
        if self.color {
            format!("\x1b[{code}m{text}\x1b[0m")
        } else {
            text.to_string()
        }
    }
}

/// Make control characters visible and cut long text on a char boundary.
fn shown(text: &str) -> String {
    let mut out = String::new();
    for (count, c) in text.chars().enumerate() {
        if count == SHOWN_BYTES {
            out.push('…');
            break;
        }
        match c {
            '\n' => out.push_str("\\n"),
            '\t' => out.push_str("\\t"),
            c if c.is_control() => out.push('�'),
            c => out.push(c),
        }
    }
    out
}

fn tail(text: &str, max: usize) -> &str {
    let mut start = text.len().saturating_sub(max);
    while !text.is_char_boundary(start) {
        start += 1;
    }
    &text[start..]
}

fn changed_lines(out: &mut String, c: &ChangedBytes, s: &Style) {
    let ctx = shown(tail(&c.context, 24));
    let _ = writeln!(
        out,
        "       {} {ctx}{}",
        s.paint("31", "-"),
        s.paint("31;1", &shown(&c.before))
    );
    let _ = writeln!(
        out,
        "       {} {ctx}{}",
        s.paint("32", "+"),
        s.paint("32;1", &shown(&c.after))
    );
}

fn finding(out: &mut String, f: &Finding, s: &Style) {
    let sev = match f.severity {
        Severity::Error => s.paint("31;1", "error  "),
        Severity::Warning => s.paint("33;1", "warning"),
    };
    let prev = f
        .previous
        .as_deref()
        .map(|p| format!(" (after {p})"))
        .unwrap_or_default();
    let _ = writeln!(
        out,
        "{sev} {} {}{prev}",
        s.paint("1", f.rule.as_str()),
        f.request
    );
    let at = f
        .changed
        .as_ref()
        .map(|c| format!(" at byte {}", c.offset))
        .unwrap_or_default();
    let _ = writeln!(out, "       {}{at}: {}", f.location, f.message);
    if let Some(c) = &f.changed {
        changed_lines(out, c, s);
    }
    if f.lost_tokens > 0 {
        let cost = f.wasted_usd.map_or_else(
            || "no price for this model".to_string(),
            |u| format!("est. ${u:.4}"),
        );
        let _ = writeln!(
            out,
            "       lost ~{} cached tokens, {cost} ({})",
            f.lost_tokens, f.model
        );
    }
    out.push('\n');
}

/// Render the report as plain text, with ANSI colour when `color` is set.
pub fn render(report: &Report, color: bool) -> String {
    let s = Style { color };
    let mut out = String::new();
    let _ = writeln!(
        out,
        "{} {} requests, {} compared pairs, price table {}\n",
        s.paint("1", "Thrift"),
        report.requests,
        report.pairs,
        report.prices.version
    );
    for f in &report.findings {
        finding(&mut out, f, &s);
    }
    let t = &report.totals;
    if report.findings.is_empty() {
        let _ = writeln!(out, "{}", s.paint("32;1", "No cache breakers found."));
        projected(&mut out, report);
        accepted(&mut out, t.suppressed);
        return out;
    }
    let _ = writeln!(
        out,
        "{} error(s), {} warning(s); ~{} cached tokens lost; est. ${:.4} wasted over these requests.",
        t.errors, t.warnings, t.lost_tokens, t.wasted_usd
    );
    projected(&mut out, report);
    if !t.unpriced_models.is_empty() {
        let _ = writeln!(
            out,
            "Not priced (add them with --prices): {}",
            t.unpriced_models.join(", ")
        );
    }
    accepted(&mut out, t.suppressed);
    out
}

/// The monthly figure and the arithmetic behind it, so a reader can check it.
fn projected(out: &mut String, report: &Report) {
    let Some(p) = &report.totals.projection else {
        return;
    };
    let _ = writeln!(
        out,
        "Projected: est. ${:.2} and ~{} cached tokens wasted per month at {} requests a day.",
        p.monthly_wasted_usd, p.monthly_lost_tokens, p.requests_per_day
    );
    let _ = writeln!(
        out,
        "  = ${:.6} wasted / {} requests read * {} requests a day * {} days",
        report.totals.wasted_usd, report.requests, p.requests_per_day, p.days_per_month
    );
}

/// Say how many findings the config file silenced, so accepted problems stay visible.
fn accepted(out: &mut String, suppressed: usize) {
    if suppressed > 0 {
        let _ = writeln!(
            out,
            "{suppressed} finding(s) accepted in the config file and not reported."
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shown_escapes_and_truncates() {
        assert_eq!(shown("a\nb"), "a\\nb");
        assert!(shown(&"x".repeat(200)).ends_with('…'));
        assert_eq!(tail("héllo", 4), "llo");
    }
}
