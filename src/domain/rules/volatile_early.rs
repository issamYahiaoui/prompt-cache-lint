//! `volatile-early`: timestamps or ids early in a prompt that is cached automatically.

use super::{Rule, RuleContext, volatile_findings};
use crate::domain::finding::{Finding, RuleId};

/// Applies to requests without explicit breakpoints, where the provider caches the
/// longest shared prefix; a value that changes early ends that prefix.
pub struct VolatileEarly;

impl Rule for VolatileEarly {
    fn id(&self) -> RuleId {
        RuleId::VolatileEarly
    }

    fn check(&self, ctx: &RuleContext<'_>) -> Vec<Finding> {
        if ctx.cur.has_breakpoints() {
            return Vec::new();
        }
        volatile_findings(
            ctx,
            self.id(),
            |_| true,
            "move it after the stable content or into the last message",
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::finding::Severity;
    use crate::domain::request::test_support::*;
    use crate::domain::request::{Provider, SegmentKind};
    use crate::domain::rules::test_support::run;

    fn req(system: &str) -> crate::domain::request::Request {
        request(
            "r",
            Provider::Openai,
            vec![
                seg(SegmentKind::System, "messages[0]", system),
                seg(SegmentKind::Message, "messages[1]", "same question"),
            ],
        )
    }

    #[test]
    fn changed_timestamp_is_an_error_with_changed_bytes() {
        let prev = req("Now: 2026-11-30T10:00:00Z. Be brief.");
        let cur = req("Now: 2026-11-30T10:05:00Z. Be brief.");
        let found = run(&VolatileEarly, Some(&prev), &cur);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].severity, Severity::Error);
        let changed = found[0].changed.as_ref().expect("changed bytes");
        assert_eq!(
            (changed.before.as_str(), changed.after.as_str()),
            ("0", "5")
        );
        assert!(found[0].explains_divergence);
    }

    #[test]
    fn lone_timestamp_is_a_warning() {
        let found = run(&VolatileEarly, None, &req("Now: 2026-11-30T10:00:00Z."));
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].severity, Severity::Warning);
    }

    #[test]
    fn stable_prompt_is_clean() {
        let a = req("You are terse.");
        assert!(run(&VolatileEarly, Some(&a), &a.clone()).is_empty());
    }
}
