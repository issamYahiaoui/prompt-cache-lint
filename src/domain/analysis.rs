//! How much of a prompt should have come from cache, and how much did.

use super::diff::Divergence;
use super::request::{Provider, Request};

/// Cache reuse between two consecutive requests, in prompt bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CacheOutcome {
    /// Bytes the current request could have read from cache.
    pub expected_hit: usize,
    /// Bytes it actually shares with what the previous request cached.
    pub actual_hit: usize,
}

impl CacheOutcome {
    pub fn lost_bytes(&self) -> usize {
        self.expected_hit.saturating_sub(self.actual_hit)
    }
}

fn same_conversation(prev: &Request, cur: &Request) -> bool {
    match (prev.first_message(), cur.first_message()) {
        (Some(a), Some(b)) => a.text == b.text,
        _ => false,
    }
}

/// Estimate cache reuse of `cur` after `prev`.
///
/// Requests from different conversations can only share the tools and system region.
/// Explicit breakpoints (Anthropic) hit only at a breakpoint boundary; automatic caching
/// (OpenAI) reuses the whole shared prefix.
pub fn analyse(prev: &Request, cur: &Request, divergence: Option<&Divergence>) -> CacheOutcome {
    let shared = divergence.map_or(prev.len().min(cur.len()), |d| d.offset);
    let same = same_conversation(prev, cur);
    match cur.provider {
        Provider::Anthropic => {
            let candidates: Vec<usize> = prev
                .breakpoint_ends()
                .into_iter()
                .filter(|&end| end <= cur.len() && (same || end <= prev.system_region_end()))
                .collect();
            CacheOutcome {
                expected_hit: candidates.iter().copied().max().unwrap_or(0),
                actual_hit: candidates
                    .iter()
                    .copied()
                    .filter(|&end| end <= shared)
                    .max()
                    .unwrap_or(0),
            }
        }
        Provider::Openai => {
            let limit = if same {
                prev.len()
            } else {
                prev.system_region_end()
            };
            let expected_hit = limit.min(cur.len());
            CacheOutcome {
                expected_hit,
                actual_hit: shared.min(expected_hit),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::diff::diverge;
    use crate::domain::request::SegmentKind;
    use crate::domain::request::test_support::*;

    fn convo(provider: Provider, system: &str, first: &str, breakpoint: bool) -> Request {
        let mut sys = seg(SegmentKind::System, "system[0]", system);
        sys.breakpoint = breakpoint;
        request(
            "r",
            provider,
            vec![sys, seg(SegmentKind::Message, "messages[0]", first)],
        )
    }

    #[test]
    fn explicit_breakpoint_lost_when_system_changes() {
        let prev = convo(Provider::Anthropic, "system v1", "hi", true);
        let cur = convo(Provider::Anthropic, "system v2", "hi", true);
        let out = analyse(&prev, &cur, diverge(&prev, &cur).as_ref());
        assert_eq!(
            out,
            CacheOutcome {
                expected_hit: 9,
                actual_hit: 0
            }
        );
        assert_eq!(out.lost_bytes(), 9);
    }

    #[test]
    fn explicit_without_breakpoints_expects_nothing() {
        let prev = convo(Provider::Anthropic, "a", "hi", false);
        let cur = convo(Provider::Anthropic, "b", "hi", false);
        assert_eq!(
            analyse(&prev, &cur, diverge(&prev, &cur).as_ref()).expected_hit,
            0
        );
    }

    #[test]
    fn automatic_other_conversation_only_expects_system() {
        let prev = convo(Provider::Openai, "sys", "question one", false);
        let cur = convo(Provider::Openai, "sys", "question two", false);
        let out = analyse(&prev, &cur, diverge(&prev, &cur).as_ref());
        assert_eq!(
            out,
            CacheOutcome {
                expected_hit: 3,
                actual_hit: 3
            }
        );
    }

    #[test]
    fn automatic_same_conversation_expects_whole_previous_prompt() {
        let prev = convo(Provider::Openai, "sys", "q", false);
        let mut cur = prev.clone();
        cur.segments
            .push(seg(SegmentKind::Message, "messages[1]", "answer"));
        let out = analyse(&prev, &cur, None);
        assert_eq!(
            out,
            CacheOutcome {
                expected_hit: 4,
                actual_hit: 4
            }
        );
    }
}
