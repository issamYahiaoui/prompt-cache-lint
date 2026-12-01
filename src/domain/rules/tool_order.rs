//! `tool-order`: the same tools sent in a different order.

use super::{Rule, RuleContext};
use crate::domain::finding::{Finding, RuleId, Severity};
use crate::domain::request::SegmentKind;

/// Tools render before the system prompt, so reordering them invalidates everything.
pub struct ToolOrder;

impl Rule for ToolOrder {
    fn id(&self) -> RuleId {
        RuleId::ToolOrder
    }

    fn check(&self, ctx: &RuleContext<'_>) -> Vec<Finding> {
        let Some(prev) = ctx.prev else {
            return Vec::new();
        };
        let (before, after) = (prev.tool_names(), ctx.cur.tool_names());
        if before == after {
            return Vec::new();
        }
        let (mut a, mut b) = (before.clone(), after.clone());
        a.sort_unstable();
        b.sort_unstable();
        if a != b {
            return Vec::new();
        }
        let mut f = ctx.finding(self.id(), Severity::Error, "tools");
        f.message = format!(
            "same {} tools in a different order: [{}] became [{}]; sort tools by name before sending",
            after.len(),
            before.join(", "),
            after.join(", ")
        );
        if let Some(d) = ctx.divergence
            && ctx.cur.segments[d.segment_index].kind == SegmentKind::Tool
        {
            f.changed = Some(d.changed.clone());
            f.explains_divergence = true;
        }
        vec![f]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::request::Provider;
    use crate::domain::request::test_support::*;
    use crate::domain::rules::test_support::run;

    #[test]
    fn reorder_is_reported_with_both_orders() {
        let prev = request("a", Provider::Openai, vec![tool("search"), tool("fetch")]);
        let cur = request("b", Provider::Openai, vec![tool("fetch"), tool("search")]);
        let found = run(&ToolOrder, Some(&prev), &cur);
        assert_eq!(found.len(), 1);
        assert!(
            found[0]
                .message
                .contains("[search, fetch] became [fetch, search]")
        );
        assert!(found[0].explains_divergence);
    }

    #[test]
    fn added_tool_is_not_a_reorder() {
        let prev = request("a", Provider::Openai, vec![tool("search")]);
        let cur = request("b", Provider::Openai, vec![tool("search"), tool("fetch")]);
        assert!(run(&ToolOrder, Some(&prev), &cur).is_empty());
    }
}
