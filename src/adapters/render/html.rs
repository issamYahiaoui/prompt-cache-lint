//! Self-contained HTML report: one file with the site's stylesheets and script inlined, so it
//! opens from disk, from a CI artifact or from the live site and looks the same. Fonts are the
//! only thing loaded by URL (`fonts/` next to the page); without them the page falls back to
//! system fonts.

use std::fmt::Write;

use crate::application::lint::Report;
use crate::domain::diff::ChangedBytes;
use crate::domain::finding::{Finding, Severity};

const INK_CSS: &str = include_str!("../../../site/ink.css");
const INK_JS: &str = include_str!("../../../site/ink.js");
const THRIFT_CSS: &str = include_str!("../../../site/thrift.css");
const SITE: &str = "https://prompt-cache-lint.mr-issam-yahiaoui.workers.dev/";
const REPO: &str = "https://github.com/issamYahiaoui/prompt-cache-lint";
const ALL_PROJECTS: &str = "https://agent-stack.mr-issam-yahiaoui.workers.dev";

/// Escape text for HTML element content and quoted attribute values.
fn esc(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            c => out.push(c),
        }
    }
    out
}

/// Show line breaks and tabs as escapes so each side of a diff stays on one line.
fn visible(text: &str) -> String {
    text.replace('\n', "\\n")
        .replace('\t', "\\t")
        .replace('\r', "\\r")
}

fn plural(n: impl Into<u64>, word: &str) -> String {
    let n = n.into();
    format!("{} {word}{}", thousands(n), if n == 1 { "" } else { "s" })
}

fn thousands(n: u64) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

fn severity(s: Severity) -> (&'static str, &'static str) {
    match s {
        Severity::Error => ("fail", "error"),
        Severity::Warning => ("warn", "warning"),
    }
}

fn head(out: &mut String) {
    out.push_str(
        "<!doctype html>\n<html lang=\"en\">\n<head>\n<meta charset=\"utf-8\">\n\
         <meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n\
         <script>try { const t = localStorage.theme; if (t === \"light\" || t === \"dark\") \
         document.documentElement.dataset.theme = t; } catch {}</script>\n\
         <title>Prompt cache report: Thrift</title>\n\
         <meta name=\"description\" content=\"What broke the prompt cache in these recorded \
         requests, with the changed bytes and the estimated cost.\">\n<style>\n",
    );
    out.push_str(INK_CSS);
    out.push_str(THRIFT_CSS);
    out.push_str(
        "</style>\n</head>\n<body>\n<a class=\"skip\" href=\"#main\">Skip to content</a>\n",
    );
    let _ = writeln!(
        out,
        "<header class=\"top\">\n  <div class=\"wrap\">\n    <a class=\"brand\" href=\"{SITE}\">Thrift</a>\n    \
         <nav aria-label=\"Elsewhere\">\n      <a data-keep href=\"{ALL_PROJECTS}\">All projects</a>\n      \
         <a data-keep href=\"{REPO}\">GitHub</a>\n    </nav>\n    \
         <button class=\"theme\" type=\"button\" aria-label=\"Light theme\"></button>\n  </div>\n</header>"
    );
}

fn totals(out: &mut String, report: &Report) {
    let t = &report.totals;
    out.push_str("<div class=\"totals\">\n<div class=\"states\">");
    if report.findings.is_empty() {
        out.push_str("<span class=\"state ok\">No cache breakers found</span>");
    }
    if t.errors > 0 {
        let _ = write!(
            out,
            "<span class=\"state fail\">{}</span>",
            plural(t.errors as u64, "error")
        );
    }
    if t.warnings > 0 {
        let _ = write!(
            out,
            "<span class=\"state warn\">{}</span>",
            plural(t.warnings as u64, "warning")
        );
    }
    let _ = writeln!(
        out,
        "</div>\n<p class=\"muted\">~{} cached tokens lost, est. ${:.4} wasted over these requests.</p>",
        thousands(t.lost_tokens),
        t.wasted_usd
    );
    if let Some(p) = &t.projection {
        let _ = writeln!(
            out,
            "<p class=\"muted\">Projected: est. ${:.2} and ~{} cached tokens wasted per month at {} a day.</p>\n\
             <p class=\"meta\">= ${:.6} wasted / {} read &times; {} a day &times; {} days</p>",
            p.monthly_wasted_usd,
            thousands(p.monthly_lost_tokens),
            plural(p.requests_per_day, "request"),
            t.wasted_usd,
            plural(report.requests as u64, "request"),
            plural(p.requests_per_day, "request"),
            p.days_per_month
        );
    }
    if !t.unpriced_models.is_empty() {
        let _ = writeln!(
            out,
            "<p class=\"meta\">Not in the price table, so not in the cost: {}.</p>",
            esc(&t.unpriced_models.join(", "))
        );
    }
    if t.suppressed > 0 {
        let _ = writeln!(
            out,
            "<p class=\"meta\">{} accepted in the config file and not reported.</p>",
            plural(t.suppressed as u64, "finding")
        );
    }
    out.push_str("</div>\n");
}

fn section(out: &mut String, id: &str, title: &str, intro: &str) {
    let _ = writeln!(
        out,
        "<section class=\"sec\" aria-labelledby=\"{id}\">\n<div class=\"head\">\n  \
         <h2 id=\"{id}\">{title}</h2>\n  <p class=\"muted\">{intro}</p>\n</div>"
    );
}

fn cost(f: &Finding) -> (String, String) {
    match f.wasted_usd {
        Some(usd) => (format!("${usd:.4}"), format!("est. ${usd:.4}")),
        None => (String::new(), "no price for this model".to_string()),
    }
}

fn table(out: &mut String, report: &Report) {
    section(
        out,
        "findings",
        "Findings",
        "One row per finding. Sort by any column, or filter the rows.",
    );
    let _ = writeln!(
        out,
        "<figure class=\"block\">\n<figcaption>{}</figcaption>\n<div class=\"scroll\">\n\
         <table class=\"data\" data-filter=\"Filter findings\">\n<thead><tr>\
         <th scope=\"col\">Severity</th><th scope=\"col\">Rule</th><th scope=\"col\">Request</th>\
         <th scope=\"col\">Segment</th><th scope=\"col\" class=\"num\">Tokens lost</th>\
         <th scope=\"col\" class=\"num\">Est. cost</th></tr></thead>\n<tbody>",
        plural(report.findings.len() as u64, "finding")
    );
    for (i, f) in report.findings.iter().enumerate() {
        let (state, word) = severity(f.severity);
        let (usd, _) = cost(f);
        let shown = match (f.lost_tokens, usd.is_empty()) {
            (0, _) => "none",
            (_, true) => "no price",
            _ => &usd,
        };
        let _ = writeln!(
            out,
            "<tr><td><span class=\"state {state}\">{word}</span></td><td><code>{}</code></td>\
             <td><a href=\"#f{}\">{}</a></td><td><code>{}</code></td>\
             <td class=\"num\" data-value=\"{}\">{}</td><td class=\"num\" data-value=\"{usd}\">{shown}</td></tr>",
            f.rule.as_str(),
            i + 1,
            esc(&f.request),
            esc(&f.location),
            f.lost_tokens,
            thousands(f.lost_tokens),
        );
    }
    out.push_str("</tbody>\n</table>\n</div>\n</figure>\n</section>\n");
}

fn diff(out: &mut String, c: &ChangedBytes) {
    let lines = format!(
        "  {} at byte {}, after: {}\n- {}\n+ {}",
        c.segment,
        c.offset,
        visible(&c.context),
        visible(&c.before),
        visible(&c.after)
    );
    let _ = writeln!(
        out,
        "<pre class=\"wrapped\"><code data-lang=\"diff\">{}</code></pre>",
        esc(&lines)
    );
}

fn detail(out: &mut String, i: usize, f: &Finding) {
    let (_, word) = severity(f.severity);
    let (_, price) = cost(f);
    let mut note = if f.lost_tokens > 0 {
        format!(
            "Lost ~{} cached tokens, {price} ({}).",
            thousands(f.lost_tokens),
            f.model
        )
    } else {
        format!("No cached tokens lost ({}).", f.model)
    };
    if let Some(p) = &f.previous {
        let _ = write!(note, " Compared with {p}.");
    }
    let _ = writeln!(
        out,
        "<li id=\"f{}\"><figure class=\"block\">\n<figcaption>{word} · {} · {}</figcaption>\n\
         <div class=\"text\"><p>{}: {}</p><p class=\"meta\">{}</p></div>",
        i + 1,
        f.rule.as_str(),
        esc(&f.request),
        esc(&f.location),
        esc(&f.message),
        esc(&note)
    );
    if let Some(c) = &f.changed {
        diff(out, c);
    }
    out.push_str("</figure></li>\n");
}

fn details(out: &mut String, report: &Report) {
    section(
        out,
        "changes",
        "Changed bytes",
        "Each finding with the bytes before and after the change. Line breaks and tabs show \
         as \\n and \\t.",
    );
    out.push_str("<ol class=\"findings\">\n");
    for (i, f) in report.findings.iter().enumerate() {
        detail(out, i, f);
    }
    out.push_str("</ol>\n</section>\n");
}

fn json(out: &mut String, report: &Report) {
    section(
        out,
        "json",
        "JSON report",
        "The same report as <code>--format json</code>.",
    );
    let text = serde_json::to_string_pretty(report).expect("report serialises");
    let _ = writeln!(
        out,
        "<figure class=\"block\">\n<figcaption>report.json</figcaption>\n<pre class=\"json\">{}</pre>\n</figure>\n</section>",
        esc(&text)
    );
}

/// Render the report as one HTML page.
pub fn render(report: &Report) -> String {
    let mut out = String::new();
    head(&mut out);
    let _ = writeln!(
        out,
        "<main id=\"main\" class=\"wrap\">\n<section class=\"hero\">\n<div class=\"head\">\n  \
         <h1>Prompt cache report</h1>\n  <p class=\"lead\">{}, {}. Costs from the price table \
         dated {}.</p>\n</div>",
        plural(report.requests as u64, "request"),
        plural(report.pairs as u64, "compared pair"),
        esc(&report.prices.version)
    );
    totals(&mut out, report);
    out.push_str("</section>\n");
    if !report.findings.is_empty() {
        table(&mut out, report);
        details(&mut out, report);
    }
    json(&mut out, report);
    let _ = writeln!(
        out,
        "</main>\n<footer class=\"foot\">\n  <div class=\"wrap\">\n    <span>Thrift {}. MIT licensed.</span>\n    \
         <a href=\"{REPO}\">Source</a>\n  </div>\n</footer>\n<script>\n{INK_JS}</script>\n</body>\n</html>",
        esc(&report.version)
    );
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escapes_markup_and_quotes() {
        assert_eq!(
            esc("<script>\"a\" & 'b'</script>"),
            "&lt;script&gt;&quot;a&quot; &amp; &#39;b&#39;&lt;/script&gt;"
        );
    }

    #[test]
    fn groups_thousands() {
        assert_eq!(thousands(0), "0");
        assert_eq!(thousands(999), "999");
        assert_eq!(thousands(1_000), "1,000");
        assert_eq!(thousands(12_345_678), "12,345,678");
        assert_eq!(plural(1u64, "request"), "1 request");
        assert_eq!(plural(2_000u64, "request"), "2,000 requests");
    }

    #[test]
    fn inlined_assets_cannot_close_their_tags() {
        assert!(!INK_JS.contains("</script"));
        assert!(!INK_CSS.contains("</style") && !THRIFT_CSS.contains("</style"));
    }
}
