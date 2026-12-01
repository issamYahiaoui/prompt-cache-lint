//! `system-changed`: the system prompt differs between consecutive calls.

use super::{Rule, RuleContext};
use crate::domain::diff::changed_bytes;
use crate::domain::finding::{Finding, RuleId, Severity};
use crate::domain::request::{Request, SegmentKind};

/// A changed system prompt invalidates the cache from the change onwards. A change that
/// sits inside a volatile value is left to the volatile rules, which explain it better.
pub struct SystemChanged;

fn system_text(r: &Request) -> (String, usize) {
    let start = r
        .segments_of(SegmentKind::System)
        .next()
        .map_or(0, |(i, _)| r.offsets()[i]);
    let text = r
        .segments_of(SegmentKind::System)
        .map(|(_, s)| s.text.as_str())
        .collect();
    (text, start)
}

impl Rule for SystemChanged {
    fn id(&self) -> RuleId {
        RuleId::SystemChanged
    }

    fn check(&self, ctx: &RuleContext<'_>) -> Vec<Finding> {
        let Some(prev) = ctx.prev else {
            return Vec::new();
        };
        let ((before, _), (after, start)) = (system_text(prev), system_text(ctx.cur));
        if before == after {
            return Vec::new();
        }
        let changed = changed_bytes("system", start, &before, &after);
        if ctx.volatile.iter().any(|m| m.contains(changed.offset)) {
            return Vec::new();
        }
        let mut f = ctx.finding(self.id(), Severity::Error, &ctx.label_at(changed.offset));
        f.message = format!(
            "system prompt changed between consecutive calls ({} bytes became {})",
            changed.before.len(),
            changed.after.len()
        );
        f.explains_divergence = ctx
            .divergence
            .is_some_and(|d| ctx.cur.segments[d.segment_index].kind == SegmentKind::System);
        f.changed = Some(changed);
        vec![f]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::request::Provider;
    use crate::domain::request::test_support::*;
    use crate::domain::rules::test_support::run;

    fn req(system: &str) -> Request {
        request(
            "r",
            Provider::Anthropic,
            vec![seg(SegmentKind::System, "system[0]", system)],
        )
    }

    #[test]
    fn edited_instructions_are_reported() {
        let found = run(&SystemChanged, Some(&req("Be brief.")), &req("Be concise."));
        assert_eq!(found.len(), 1);
        let changed = found[0].changed.as_ref().expect("changed");
        assert_eq!(
            (changed.before.as_str(), changed.after.as_str()),
            ("brief", "concise")
        );
        assert!(found[0].explains_divergence);
    }

    #[test]
    fn change_inside_a_timestamp_is_left_to_volatile_rules() {
        let found = run(
            &SystemChanged,
            Some(&req("At 2026-11-30T10:00:00Z")),
            &req("At 2026-11-30T10:05:00Z"),
        );
        assert!(found.is_empty());
    }
}
