//! Lint rules. Each rule is a strategy over one request and its predecessor; the
//! registry fixes the order they run in.

mod breakpoint_after_volatile;
mod prefix_changed;
mod system_changed;
mod tool_order;
mod volatile_early;

use super::analysis::CacheOutcome;
use super::diff::Divergence;
use super::finding::{Finding, RuleId, Severity};
use super::request::Request;
use super::volatile::VolatileMatch;

pub use prefix_changed::prefix_changed;

/// Everything a rule may look at for one request.
pub struct RuleContext<'a> {
    pub cur: &'a Request,
    pub prev: Option<&'a Request>,
    pub divergence: Option<&'a Divergence>,
    pub outcome: CacheOutcome,
    /// Volatile values in `cur`.
    pub volatile: &'a [VolatileMatch],
}

impl RuleContext<'_> {
    pub(crate) fn finding(&self, rule: RuleId, severity: Severity, location: &str) -> Finding {
        Finding {
            rule,
            severity,
            request: self.cur.id.clone(),
            position: self.cur.position,
            previous: self.prev.map(|p| p.id.clone()),
            model: self.cur.model.clone(),
            location: location.to_string(),
            message: String::new(),
            changed: None,
            lost_tokens: 0,
            wasted_usd: None,
            explains_divergence: false,
        }
    }

    /// True when the first difference from the previous request falls inside `m`
    /// and inside the region that should have been read from cache.
    pub(crate) fn confirms(&self, m: &VolatileMatch) -> bool {
        self.divergence
            .is_some_and(|d| m.contains(d.offset) && d.offset < self.outcome.expected_hit)
    }

    pub(crate) fn label_at(&self, offset: usize) -> String {
        self.cur
            .segment_at(offset)
            .map_or_else(String::new, |i| self.cur.segments[i].label.clone())
    }
}

/// A lint rule.
pub trait Rule: Sync {
    fn id(&self) -> RuleId;
    fn check(&self, ctx: &RuleContext<'_>) -> Vec<Finding>;
}

/// The four rules from the spec, in report order.
pub fn registry() -> &'static [&'static dyn Rule] {
    &[
        &volatile_early::VolatileEarly,
        &breakpoint_after_volatile::BreakpointAfterVolatile,
        &tool_order::ToolOrder,
        &system_changed::SystemChanged,
    ]
}

/// Shared logic of the two volatile rules: report matches that broke the cache
/// (error) or sit in the tools and system region (warning).
pub(crate) fn volatile_findings(
    ctx: &RuleContext<'_>,
    rule: RuleId,
    in_scope: impl Fn(&VolatileMatch) -> bool,
    why: &str,
) -> Vec<Finding> {
    let system_end = ctx.cur.system_region_end();
    ctx.volatile
        .iter()
        .filter(|m| in_scope(m))
        .filter_map(|m| {
            let confirmed = ctx.confirms(m);
            if !confirmed && m.end > system_end {
                return None;
            }
            let severity = if confirmed {
                Severity::Error
            } else {
                Severity::Warning
            };
            let mut f = ctx.finding(rule, severity, &ctx.label_at(m.start));
            f.message = if confirmed {
                format!(
                    "{} \"{}\" changed and broke the cached prefix; {why}",
                    m.kind.describe(),
                    m.text
                )
            } else {
                format!(
                    "{} \"{}\" in the cached prefix; {why}",
                    m.kind.describe(),
                    m.text
                )
            };
            if confirmed {
                f.changed = ctx.divergence.map(|d| d.changed.clone());
                f.explains_divergence = true;
            }
            Some(f)
        })
        .collect()
}

#[cfg(test)]
pub(crate) mod test_support {
    use super::*;
    use crate::domain::analysis::analyse;
    use crate::domain::diff::diverge;
    use crate::domain::volatile::find_volatile;

    /// Run one rule over `cur` after `prev`, the way the use case does.
    pub fn run(rule: &dyn Rule, prev: Option<&Request>, cur: &Request) -> Vec<Finding> {
        let divergence = prev.and_then(|p| diverge(p, cur));
        let outcome = prev.map_or_else(CacheOutcome::default, |p| {
            analyse(p, cur, divergence.as_ref(), 0)
        });
        let offsets = cur.offsets();
        let volatile: Vec<VolatileMatch> = cur
            .segments
            .iter()
            .enumerate()
            .flat_map(|(i, s)| find_volatile(&s.text, offsets[i]))
            .collect();
        rule.check(&RuleContext {
            cur,
            prev,
            divergence: divergence.as_ref(),
            outcome,
            volatile: &volatile,
        })
    }
}
