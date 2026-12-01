//! `prefix-changed`: cached bytes lost for a reason none of the other rules names.

use super::RuleContext;
use crate::domain::finding::{Finding, RuleId, Severity};

/// Fallback so every lost cached token is accounted for. Run only when cache was lost
/// and no other finding explains the divergence.
pub fn prefix_changed(ctx: &RuleContext<'_>) -> Option<Finding> {
    let d = ctx.divergence?;
    if ctx.outcome.lost_bytes() == 0 {
        return None;
    }
    let label = ctx.cur.segments[d.segment_index].label.clone();
    let mut f = ctx.finding(RuleId::PrefixChanged, Severity::Warning, &label);
    f.message = format!("cached prefix changed in {label}");
    f.changed = Some(d.changed.clone());
    f.explains_divergence = true;
    Some(f)
}
