//! How much of a prompt should have come from cache, and how much did.

use super::cost::estimate_tokens;
use super::diff::Divergence;
use super::request::{Provider, Request};

/// Cache reuse between two consecutive requests, in prompt bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CacheOutcome {
    /// Bytes the current request could have read from cache.
    pub expected_hit: usize,
    /// Bytes it actually shares with what the previous request cached.
    pub actual_hit: usize,
    /// End of the last 1-hour breakpoint of the current request, when it lies past
    /// `actual_hit`. Lost bytes before it are written again at the 1-hour price.
    pub one_hour_end: Option<usize>,
}

impl CacheOutcome {
    pub fn lost_bytes(&self) -> usize {
        self.expected_hit.saturating_sub(self.actual_hit)
    }

    /// Lost bytes that are written again to a 1-hour entry. Following the provider's
    /// billing for mixed lifetimes, everything from the last hit up to the last 1-hour
    /// breakpoint is a 1-hour write; the rest is a 5-minute write.
    pub fn lost_one_hour_bytes(&self) -> usize {
        self.one_hour_end.map_or(0, |end| {
            end.min(self.expected_hit).saturating_sub(self.actual_hit)
        })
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
/// (OpenAI) reuses the whole shared prefix. A prefix shorter than `min_tokens` is never
/// cached, so it counts neither as an expected nor as an actual hit.
pub fn analyse(
    prev: &Request,
    cur: &Request,
    divergence: Option<&Divergence>,
    min_tokens: u64,
) -> CacheOutcome {
    let shared = divergence.map_or(prev.len().min(cur.len()), |d| d.offset);
    let same = same_conversation(prev, cur);
    let cacheable = |bytes: usize| estimate_tokens(bytes) >= min_tokens;
    match cur.provider {
        Provider::Anthropic => {
            let candidates: Vec<usize> = prev
                .breakpoint_ends()
                .into_iter()
                .filter(|&end| {
                    cacheable(end) && end <= cur.len() && (same || end <= prev.system_region_end())
                })
                .collect();
            let actual_hit = candidates
                .iter()
                .copied()
                .filter(|&end| end <= shared)
                .max()
                .unwrap_or(0);
            CacheOutcome {
                expected_hit: candidates.iter().copied().max().unwrap_or(0),
                actual_hit,
                one_hour_end: cur.last_one_hour_end().filter(|&end| end > actual_hit),
            }
        }
        Provider::Openai => {
            let limit = if same {
                prev.len()
            } else {
                prev.system_region_end()
            };
            let expected_hit = Some(limit.min(cur.len())).filter(|&b| cacheable(b));
            let actual_hit = Some(shared).filter(|&b| cacheable(b));
            CacheOutcome {
                expected_hit: expected_hit.unwrap_or(0),
                actual_hit: actual_hit.min(expected_hit).unwrap_or(0),
                one_hour_end: None,
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::diff::diverge;
    use crate::domain::request::test_support::*;
    use crate::domain::request::{CacheTtl, SegmentKind};

    fn convo(provider: Provider, system: &str, first: &str, breakpoint: bool) -> Request {
        let mut sys = seg(SegmentKind::System, "system[0]", system);
        sys.breakpoint = breakpoint.then_some(CacheTtl::FiveMinutes);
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
        let out = analyse(&prev, &cur, diverge(&prev, &cur).as_ref(), 0);
        assert_eq!(
            out,
            CacheOutcome {
                expected_hit: 9,
                actual_hit: 0,
                one_hour_end: None
            }
        );
        assert_eq!(out.lost_bytes(), 9);
    }

    fn with_ttl(mut r: Request, ttls: &[Option<CacheTtl>]) -> Request {
        for (seg, ttl) in r.segments.iter_mut().zip(ttls) {
            seg.breakpoint = *ttl;
        }
        r
    }

    #[test]
    fn one_hour_breakpoint_marks_lost_bytes_as_one_hour_writes() {
        let one_hour = [Some(CacheTtl::OneHour), Some(CacheTtl::FiveMinutes)];
        let prev = with_ttl(
            convo(Provider::Anthropic, "system v1", "hi", true),
            &one_hour,
        );
        let cur = with_ttl(
            convo(Provider::Anthropic, "system v2", "hi", true),
            &one_hour,
        );
        let out = analyse(&prev, &cur, diverge(&prev, &cur).as_ref(), 0);
        // 9 bytes of system and 2 of message; the 1-hour entry ends after the system.
        assert_eq!((out.expected_hit, out.actual_hit), (11, 0));
        assert_eq!(out.lost_bytes(), 11);
        assert_eq!(out.lost_one_hour_bytes(), 9);
    }

    #[test]
    fn one_hour_breakpoint_before_the_hit_costs_nothing_extra() {
        let ttls = [Some(CacheTtl::OneHour), Some(CacheTtl::FiveMinutes)];
        let prev = with_ttl(convo(Provider::Anthropic, "sys", "hi", true), &ttls);
        let cur = with_ttl(convo(Provider::Anthropic, "sys", "ho", true), &ttls);
        let out = analyse(&prev, &cur, diverge(&prev, &cur).as_ref(), 0);
        assert_eq!(out.actual_hit, 3);
        assert_eq!(out.one_hour_end, None);
        assert_eq!(out.lost_one_hour_bytes(), 0);
    }

    #[test]
    fn explicit_without_breakpoints_expects_nothing() {
        let prev = convo(Provider::Anthropic, "a", "hi", false);
        let cur = convo(Provider::Anthropic, "b", "hi", false);
        assert_eq!(
            analyse(&prev, &cur, diverge(&prev, &cur).as_ref(), 0).expected_hit,
            0
        );
    }

    #[test]
    fn automatic_other_conversation_only_expects_system() {
        let prev = convo(Provider::Openai, "sys", "question one", false);
        let cur = convo(Provider::Openai, "sys", "question two", false);
        let out = analyse(&prev, &cur, diverge(&prev, &cur).as_ref(), 0);
        assert_eq!(
            out,
            CacheOutcome {
                expected_hit: 3,
                actual_hit: 3,
                one_hour_end: None
            }
        );
    }

    #[test]
    fn automatic_same_conversation_expects_whole_previous_prompt() {
        let prev = convo(Provider::Openai, "sys", "q", false);
        let mut cur = prev.clone();
        cur.segments
            .push(seg(SegmentKind::Message, "messages[1]", "answer"));
        let out = analyse(&prev, &cur, None, 0);
        assert_eq!(
            out,
            CacheOutcome {
                expected_hit: 4,
                actual_hit: 4,
                one_hour_end: None
            }
        );
    }

    #[test]
    fn explicit_breakpoint_below_minimum_is_not_a_hit() {
        let prev = convo(Provider::Anthropic, "system v1", "hi", true);
        let cur = convo(Provider::Anthropic, "system v2", "hi", true);
        let d = diverge(&prev, &cur);
        assert_eq!(analyse(&prev, &cur, d.as_ref(), 3).expected_hit, 9);
        assert_eq!(analyse(&prev, &cur, d.as_ref(), 4), CacheOutcome::default());
    }

    #[test]
    fn automatic_prefix_below_minimum_is_not_a_hit() {
        let prev = convo(Provider::Openai, "sys", "question one", false);
        let mut cur = convo(Provider::Openai, "sys!", "question one", false);
        let d = diverge(&prev, &cur);
        // 15 bytes expected (4 tokens), 3 shared (1 token).
        assert_eq!(
            analyse(&prev, &cur, d.as_ref(), 2),
            CacheOutcome {
                expected_hit: 15,
                actual_hit: 0,
                one_hour_end: None
            }
        );
        assert_eq!(analyse(&prev, &cur, d.as_ref(), 5), CacheOutcome::default());
        cur = prev.clone();
        assert_eq!(analyse(&prev, &cur, None, 5), CacheOutcome::default());
    }
}
