//! `breakpoint-after-volatile`: a cache breakpoint placed after content that changes.

use super::{Rule, RuleContext, volatile_findings};
use crate::domain::finding::{Finding, RuleId};

/// Applies to requests with explicit breakpoints. A breakpoint caches everything before
/// it, so a volatile value before the last breakpoint makes that entry unreusable.
pub struct BreakpointAfterVolatile;

impl Rule for BreakpointAfterVolatile {
    fn id(&self) -> RuleId {
        RuleId::BreakpointAfterVolatile
    }

    fn check(&self, ctx: &RuleContext<'_>) -> Vec<Finding> {
        let Some(last) = ctx.cur.breakpoint_ends().into_iter().max() else {
            return Vec::new();
        };
        volatile_findings(
            ctx,
            self.id(),
            |m| m.start < last,
            "put the breakpoint before it or move the value after the breakpoint",
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::finding::Severity;
    use crate::domain::request::test_support::*;
    use crate::domain::request::{CacheTtl, Provider, Request, SegmentKind};
    use crate::domain::rules::test_support::run;

    fn req(stamp: &str, breakpoint_on_system: bool) -> Request {
        let mut system = seg(
            SegmentKind::System,
            "system[0]",
            &format!("Session {stamp}"),
        );
        system.breakpoint = breakpoint_on_system.then_some(CacheTtl::FiveMinutes);
        request(
            "r",
            Provider::Anthropic,
            vec![system, seg(SegmentKind::Message, "messages[0]", "hello")],
        )
    }

    #[test]
    fn changed_value_before_breakpoint_is_an_error() {
        let prev = req("123e4567-e89b-12d3-a456-426614174000", true);
        let cur = req("923e4567-e89b-12d3-a456-426614174000", true);
        let found = run(&BreakpointAfterVolatile, Some(&prev), &cur);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].severity, Severity::Error);
        assert_eq!(found[0].location, "system[0]");
    }

    #[test]
    fn no_breakpoint_means_no_finding() {
        let prev = req("123e4567-e89b-12d3-a456-426614174000", false);
        assert!(run(&BreakpointAfterVolatile, None, &prev).is_empty());
    }
}
