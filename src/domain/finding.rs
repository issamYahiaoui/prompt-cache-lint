//! What a rule reports.

use serde::Serialize;

use super::diff::ChangedBytes;
use super::request::Position;

/// Stable rule identifiers, used in reports and documentation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum RuleId {
    VolatileEarly,
    ToolOrder,
    SystemChanged,
    BreakpointAfterVolatile,
    PrefixChanged,
}

impl RuleId {
    /// Every rule, in report order.
    pub const ALL: [RuleId; 5] = [
        Self::VolatileEarly,
        Self::ToolOrder,
        Self::SystemChanged,
        Self::BreakpointAfterVolatile,
        Self::PrefixChanged,
    ];

    /// Comma-separated rule names, for error messages.
    pub fn names() -> String {
        Self::ALL.map(Self::as_str).join(", ")
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::VolatileEarly => "volatile-early",
            Self::ToolOrder => "tool-order",
            Self::SystemChanged => "system-changed",
            Self::BreakpointAfterVolatile => "breakpoint-after-volatile",
            Self::PrefixChanged => "prefix-changed",
        }
    }
}

/// `Error` means the cache was broken between two observed requests; `Warning` means it
/// is likely to break.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    Warning,
    Error,
}

/// One problem found in one request.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Finding {
    pub rule: RuleId,
    pub severity: Severity,
    pub request: String,
    /// Where `request` starts in its file.
    #[serde(flatten)]
    pub position: Position,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub previous: Option<String>,
    pub model: String,
    /// Segment label where the problem sits.
    pub location: String,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub changed: Option<ChangedBytes>,
    /// Cached tokens lost on this request because of this finding.
    pub lost_tokens: u64,
    /// Estimated extra spend in USD, absent when the model is not in the price table.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub wasted_usd: Option<f64>,
    /// True when this finding explains where the prompt first diverged from the previous one.
    #[serde(skip)]
    pub explains_divergence: bool,
}

impl Finding {
    /// Key used to report an unconfirmed warning once per run instead of once per request.
    pub fn dedupe_key(&self) -> (RuleId, String, String) {
        (self.rule, self.location.clone(), self.message.clone())
    }
}
