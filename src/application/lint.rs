//! The lint use case: run every rule over every request and price the findings.

use std::collections::{BTreeSet, HashMap, HashSet};

use serde::Serialize;

use super::ports::RequestStream;
use crate::domain::analysis::{CacheOutcome, analyse};
use crate::domain::cost::{LostTokens, PriceTable, estimate_tokens, wasted_usd};
use crate::domain::diff::diverge;
use crate::domain::finding::{Finding, Severity};
use crate::domain::projection::{Projection, project};
use crate::domain::request::Request;
use crate::domain::rules::{RuleContext, prefix_changed, registry};
use crate::domain::suppression::{Suppression, is_suppressed};
use crate::domain::volatile::{VolatileMatch, find_volatile};

/// Version and origin of the price table used.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct PriceInfo {
    pub version: String,
    pub source: String,
}

/// Run totals.
#[derive(Debug, Clone, PartialEq, Serialize, Default)]
pub struct Totals {
    pub errors: usize,
    pub warnings: usize,
    pub lost_tokens: u64,
    pub wasted_usd: f64,
    /// Models seen with lost cache but no price, so `wasted_usd` leaves them out.
    pub unpriced_models: Vec<String>,
    /// Findings silenced by the config file; left out of every other total.
    pub suppressed: usize,
    /// Waste scaled to a daily request count, when one was given.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub projection: Option<Projection>,
}

/// Everything a run found.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Report {
    pub version: String,
    pub prices: PriceInfo,
    pub requests: usize,
    pub pairs: usize,
    pub findings: Vec<Finding>,
    pub totals: Totals,
}

impl Report {
    /// Highest severity found, if any.
    pub fn worst(&self) -> Option<Severity> {
        self.findings.iter().map(|f| f.severity).max()
    }

    /// Add the monthly waste at `requests_per_day` to the totals.
    pub fn project_monthly(&mut self, requests_per_day: u64) {
        let t = &self.totals;
        self.totals.projection = Some(project(
            t.wasted_usd,
            t.lost_tokens,
            self.requests,
            requests_per_day,
        ));
    }
}

fn volatile_of(r: &Request) -> Vec<VolatileMatch> {
    let offsets = r.offsets();
    r.segments
        .iter()
        .enumerate()
        .flat_map(|(i, s)| find_volatile(&s.text, offsets[i]))
        .collect()
}

fn check(cur: &Request, prev: Option<&Request>, min_tokens: u64) -> (Vec<Finding>, CacheOutcome) {
    let divergence = prev.and_then(|p| diverge(p, cur));
    let outcome_with = |min| {
        prev.map_or_else(CacheOutcome::default, |p| {
            analyse(p, cur, divergence.as_ref(), min)
        })
    };
    let outcome = outcome_with(min_tokens);
    let volatile = volatile_of(cur);
    let ctx = RuleContext {
        cur,
        prev,
        divergence: divergence.as_ref(),
        outcome,
        volatile: &volatile,
    };
    let mut findings: Vec<Finding> = registry().iter().flat_map(|r| r.check(&ctx)).collect();
    if outcome.lost_bytes() > 0 && !findings.iter().any(|f| f.explains_divergence) {
        findings.extend(prefix_changed(&ctx));
    }
    if outcome.lost_bytes() == 0 && min_tokens > 0 && outcome_with(0).lost_bytes() > 0 {
        note_below_minimum(&mut findings, min_tokens);
    }
    (findings, outcome)
}

/// The change hit a prefix too short to be cached, so the finding stands but costs nothing.
fn note_below_minimum(findings: &mut [Finding], min_tokens: u64) {
    if let Some(f) = findings.iter_mut().find(|f| f.explains_divergence) {
        f.message.push_str(&format!(
            "; no tokens lost: the cached prefix is below the model's {min_tokens}-token minimum"
        ));
    }
}

/// Put the lost tokens and their price on the finding that explains the divergence.
fn price(findings: &mut [Finding], outcome: CacheOutcome, cur: &Request, prices: &PriceTable) {
    let Some(f) = findings.iter_mut().find(|f| f.explains_divergence) else {
        return;
    };
    let lost = LostTokens {
        total: estimate_tokens(outcome.lost_bytes()),
        one_hour: estimate_tokens(outcome.lost_one_hour_bytes()),
    };
    f.lost_tokens = lost.total;
    f.wasted_usd = prices
        .lookup(&cur.model)
        .map(|p| wasted_usd(p, cur.provider, lost));
}

/// Lint every stream. Each request is compared with the previous request for the same
/// model in the same stream. Findings matching a suppression are counted, not reported.
pub fn lint(
    streams: &[RequestStream],
    prices: &PriceTable,
    suppressions: &[Suppression],
) -> Report {
    let mut findings = Vec::new();
    let mut suppressed = 0;
    let mut seen_warnings = HashSet::new();
    let mut unpriced = BTreeSet::new();
    let (mut requests, mut pairs) = (0, 0);
    for stream in streams {
        let mut last: HashMap<&str, &Request> = HashMap::new();
        for cur in &stream.requests {
            requests += 1;
            let prev = last.insert(cur.model.as_str(), cur);
            pairs += usize::from(prev.is_some());
            let (mut found, outcome) = check(cur, prev, prices.min_cache_tokens(&cur.model));
            price(&mut found, outcome, cur, prices);
            for f in found {
                let repeat = !f.explains_divergence && !seen_warnings.insert(f.dedupe_key());
                if f.severity == Severity::Warning && repeat {
                    continue;
                }
                if is_suppressed(suppressions, &f) {
                    suppressed += 1;
                    continue;
                }
                if f.lost_tokens > 0 && f.wasted_usd.is_none() {
                    unpriced.insert(f.model.clone());
                }
                findings.push(f);
            }
        }
    }
    let totals = Totals {
        errors: findings
            .iter()
            .filter(|f| f.severity == Severity::Error)
            .count(),
        warnings: findings
            .iter()
            .filter(|f| f.severity == Severity::Warning)
            .count(),
        lost_tokens: findings.iter().map(|f| f.lost_tokens).sum(),
        // An empty f64 sum is -0.0; adding 0.0 keeps "$-0.0000" out of the report.
        wasted_usd: (findings.iter().filter_map(|f| f.wasted_usd).sum::<f64>() * 1e6).round() / 1e6
            + 0.0,
        unpriced_models: unpriced.into_iter().collect(),
        suppressed,
        projection: None,
    };
    Report {
        version: env!("CARGO_PKG_VERSION").to_string(),
        prices: PriceInfo {
            version: prices.version.clone(),
            source: prices.source.clone(),
        },
        requests,
        pairs,
        findings,
        totals,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::cost::ModelPrice;
    use crate::domain::finding::RuleId;
    use crate::domain::request::test_support::*;
    use crate::domain::request::{CacheTtl, Provider, SegmentKind};

    fn prices() -> PriceTable {
        PriceTable {
            version: "test".into(),
            source: "test".into(),
            models: vec![ModelPrice {
                id: "claude-sonnet-5-5".into(),
                input: 2.0,
                cache_write: 2.5,
                cache_write_1h: Some(4.0),
                cache_read: 0.1,
                output: 10.0,
                min_cache_tokens: Some(512),
            }],
        }
    }

    fn req(id: &str, system: &str) -> Request {
        let mut s = seg(SegmentKind::System, "system[0]", system);
        s.breakpoint = Some(CacheTtl::FiveMinutes);
        request(
            id,
            Provider::Anthropic,
            vec![s, seg(SegmentKind::Message, "messages[0]", "q")],
        )
    }

    #[test]
    fn system_change_is_priced() {
        let stream = RequestStream {
            name: "s".into(),
            requests: vec![req("1", &"x".repeat(4000)), req("2", &"y".repeat(4000))],
        };
        let report = lint(&[stream], &prices(), &[]);
        assert_eq!((report.requests, report.pairs), (2, 1));
        assert_eq!(report.findings.len(), 1);
        let f = &report.findings[0];
        assert_eq!(f.rule, RuleId::SystemChanged);
        assert_eq!(f.lost_tokens, 1000);
        assert!((f.wasted_usd.unwrap_or_default() - 0.0024).abs() < 1e-9);
        assert_eq!(report.worst(), Some(Severity::Error));
    }

    #[test]
    fn system_change_under_one_hour_breakpoint_is_priced_at_the_one_hour_write() {
        let one_hour = |id: &str, system: &str| {
            let mut r = req(id, system);
            r.segments[0].breakpoint = Some(CacheTtl::OneHour);
            r
        };
        let stream = RequestStream {
            name: "s".into(),
            requests: vec![
                one_hour("1", &"x".repeat(4000)),
                one_hour("2", &"y".repeat(4000)),
            ],
        };
        let f = &lint(&[stream], &prices(), &[]).findings[0];
        assert_eq!(f.lost_tokens, 1000);
        // 1000 tokens at 4.0 - 0.1 per million, against 2.5 - 0.1 for a 5-minute entry.
        assert!((f.wasted_usd.unwrap_or_default() - 0.0039).abs() < 1e-9);
    }

    #[test]
    fn repeated_unconfirmed_warning_is_reported_once() {
        let stream = RequestStream {
            name: "s".into(),
            requests: vec![
                req("1", "Docs as of 2025-01-01."),
                req("2", "Docs as of 2025-01-01."),
            ],
        };
        let report = lint(&[stream], &prices(), &[]);
        assert_eq!(report.findings.len(), 1);
        assert_eq!(report.totals.warnings, 1);
    }

    #[test]
    fn unexplained_loss_falls_back_to_prefix_changed() {
        let mut a = req("1", &"same ".repeat(500));
        a.segments.insert(0, tool("x"));
        let mut b = req("2", &"same ".repeat(500));
        b.segments.insert(0, tool("y"));
        let stream = RequestStream {
            name: "s".into(),
            requests: vec![a, b],
        };
        let report = lint(&[stream], &prices(), &[]);
        assert_eq!(report.findings.len(), 1);
        assert_eq!(report.findings[0].rule, RuleId::PrefixChanged);
        assert!(report.findings[0].lost_tokens > 0);
    }

    #[test]
    fn suppressed_findings_leave_every_total() {
        let stream = RequestStream {
            name: "s".into(),
            requests: vec![req("1", &"x".repeat(4000)), req("2", &"y".repeat(4000))],
        };
        let accept = [Suppression {
            rule: RuleId::SystemChanged,
            location: Some("system[0]".into()),
        }];
        let report = lint(&[stream], &prices(), &accept);
        assert!(report.findings.is_empty());
        assert_eq!(report.worst(), None);
        assert_eq!(report.totals.suppressed, 1);
        assert_eq!((report.totals.errors, report.totals.lost_tokens), (0, 0));
        assert_eq!(report.totals.wasted_usd, 0.0);
    }

    #[test]
    fn projection_scales_the_run_totals() {
        let stream = RequestStream {
            name: "s".into(),
            requests: vec![req("1", &"x".repeat(4000)), req("2", &"y".repeat(4000))],
        };
        let mut report = lint(&[stream], &prices(), &[]);
        assert_eq!(report.totals.projection, None);
        report.project_monthly(1000);
        let p = report.totals.projection.expect("projected");
        // $0.0024 over 2 requests, 1000 a day for 30 days: 0.0024 / 2 * 30,000 = $36.
        assert!((p.monthly_wasted_usd - 36.0).abs() < 1e-9);
        assert_eq!(p.monthly_lost_tokens, 15_000_000);
    }

    #[test]
    fn change_below_minimum_cacheable_length_loses_nothing() {
        let stream = RequestStream {
            name: "s".into(),
            requests: vec![req("1", &"x".repeat(2000)), req("2", &"y".repeat(2000))],
        };
        let report = lint(&[stream], &prices(), &[]);
        assert_eq!(report.findings.len(), 1);
        let f = &report.findings[0];
        assert_eq!(f.rule, RuleId::SystemChanged);
        assert_eq!(f.lost_tokens, 0);
        assert_eq!(f.wasted_usd, Some(0.0));
        assert!(f.message.contains("512-token minimum"), "{}", f.message);
        assert_eq!(report.totals.lost_tokens, 0);
    }
}
