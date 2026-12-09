//! Accepted findings: a rule, optionally narrowed to one segment, that the team has decided
//! to live with.

use std::str::FromStr;

use super::finding::{Finding, RuleId};

/// An unknown rule name in a suppression.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("unknown rule \"{0}\"; expected one of {list}", list = RuleId::names())]
pub struct UnknownRule(pub String);

impl FromStr for RuleId {
    type Err = UnknownRule;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        RuleId::ALL
            .into_iter()
            .find(|r| r.as_str() == s)
            .ok_or_else(|| UnknownRule(s.to_string()))
    }
}

/// Silences findings of one rule, everywhere or at one segment label such as `system[0]`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Suppression {
    pub rule: RuleId,
    pub location: Option<String>,
}

impl Suppression {
    pub fn matches(&self, finding: &Finding) -> bool {
        self.rule == finding.rule
            && self
                .location
                .as_deref()
                .is_none_or(|l| l == finding.location)
    }
}

/// True when any suppression in the list matches the finding.
pub fn is_suppressed(suppressions: &[Suppression], finding: &Finding) -> bool {
    suppressions.iter().any(|s| s.matches(finding))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::finding::Severity;

    fn finding(rule: RuleId, location: &str) -> Finding {
        Finding {
            rule,
            severity: Severity::Warning,
            request: "f#1".into(),
            position: Default::default(),
            previous: None,
            model: "m".into(),
            location: location.into(),
            message: String::new(),
            changed: None,
            lost_tokens: 0,
            wasted_usd: None,
            explains_divergence: false,
        }
    }

    #[test]
    fn rule_names_round_trip() {
        for rule in RuleId::ALL {
            assert_eq!(rule.as_str().parse::<RuleId>(), Ok(rule));
        }
        let err = "volatile".parse::<RuleId>().expect_err("unknown");
        assert!(err.to_string().contains("volatile-early"), "{err}");
    }

    #[test]
    fn location_narrows_the_rule() {
        let s = Suppression {
            rule: RuleId::VolatileEarly,
            location: Some("system[0]".into()),
        };
        assert!(s.matches(&finding(RuleId::VolatileEarly, "system[0]")));
        assert!(!s.matches(&finding(RuleId::VolatileEarly, "messages[0]")));
        assert!(!s.matches(&finding(RuleId::ToolOrder, "system[0]")));
    }

    #[test]
    fn no_location_matches_everywhere() {
        let s = [Suppression {
            rule: RuleId::ToolOrder,
            location: None,
        }];
        assert!(is_suppressed(&s, &finding(RuleId::ToolOrder, "tools")));
        assert!(!is_suppressed(&s, &finding(RuleId::SystemChanged, "tools")));
        assert!(!is_suppressed(&[], &finding(RuleId::ToolOrder, "tools")));
    }
}
