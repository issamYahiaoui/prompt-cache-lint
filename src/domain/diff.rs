//! Byte-level comparison of consecutive requests.

use super::request::Request;

/// The exact bytes that changed inside one segment.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct ChangedBytes {
    /// Segment label in the current request, for example `system[0]`.
    pub segment: String,
    /// Byte offset of the change in the current request's prompt.
    pub offset: usize,
    /// Up to 40 unchanged bytes before the change, for orientation.
    pub context: String,
    pub before: String,
    pub after: String,
}

/// Where two prompts first differ.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Divergence {
    /// Byte offset of the first difference, equal to the shared prefix length.
    pub offset: usize,
    /// Index of the segment in the current request where the difference starts.
    pub segment_index: usize,
    pub changed: ChangedBytes,
}

const CONTEXT_BYTES: usize = 40;

fn floor_boundary(s: &str, mut i: usize) -> usize {
    while !s.is_char_boundary(i) {
        i -= 1;
    }
    i
}

/// Length in bytes of the shared prefix of `a` and `b`, on a char boundary.
pub fn common_prefix_len(a: &str, b: &str) -> usize {
    let n = a.bytes().zip(b.bytes()).take_while(|(x, y)| x == y).count();
    floor_boundary(a, n)
}

/// The changed span between two versions of one text, as `(start, before, after)`.
pub fn changed_span<'a>(before: &'a str, after: &'a str) -> (usize, &'a str, &'a str) {
    let p = common_prefix_len(before, after);
    let (rb, ra) = (&before[p..], &after[p..]);
    let max_suffix = rb.len().min(ra.len());
    let mut s = rb
        .bytes()
        .rev()
        .zip(ra.bytes().rev())
        .take(max_suffix)
        .take_while(|(x, y)| x == y)
        .count();
    while !rb.is_char_boundary(rb.len() - s) || !ra.is_char_boundary(ra.len() - s) {
        s -= 1;
    }
    (p, &rb[..rb.len() - s], &ra[..ra.len() - s])
}

/// Build the changed bytes of one segment pair.
pub fn changed_bytes(label: &str, base: usize, before: &str, after: &str) -> ChangedBytes {
    let (start, b, a) = changed_span(before, after);
    let ctx_start = floor_boundary(after, start.saturating_sub(CONTEXT_BYTES));
    ChangedBytes {
        segment: label.to_string(),
        offset: base + start,
        context: after[ctx_start..start].to_string(),
        before: b.to_string(),
        after: a.to_string(),
    }
}

/// First difference between two prompts. `None` when one is a prefix of the other,
/// which is ordinary conversation growth and costs nothing.
pub fn diverge(prev: &Request, cur: &Request) -> Option<Divergence> {
    let offsets = cur.offsets();
    let pairs = prev.segments.iter().zip(cur.segments.iter()).enumerate();
    for (i, (p, c)) in pairs {
        if p.text == c.text && p.kind == c.kind {
            continue;
        }
        let changed = changed_bytes(&c.label, offsets[i], &p.text, &c.text);
        return Some(Divergence {
            offset: changed.offset,
            segment_index: i,
            changed,
        });
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::request::test_support::*;
    use crate::domain::request::{Provider, SegmentKind};

    #[test]
    fn span_trims_prefix_and_suffix() {
        let (start, b, a) = changed_span("Today is 10:00 UTC", "Today is 10:05 UTC");
        assert_eq!((start, b, a), (13, "0", "5"));
    }

    #[test]
    fn span_handles_insertion_and_multibyte() {
        assert_eq!(changed_span("ab", "aXb"), (1, "", "X"));
        assert_eq!(changed_span("é1", "é2"), (2, "1", "2"));
        assert_eq!(changed_span("aé", "aè"), (1, "é", "è"));
    }

    #[test]
    fn diverge_reports_global_offset_and_context() {
        let prev = request(
            "a",
            Provider::Openai,
            vec![
                tool("x"),
                seg(SegmentKind::System, "system[0]", "Time: 10:00"),
            ],
        );
        let mut cur = prev.clone();
        cur.segments[1].text = "Time: 10:05".to_string();
        let d = diverge(&prev, &cur).expect("differs");
        assert_eq!(d.segment_index, 1);
        assert_eq!(d.offset, 12 + 10);
        assert_eq!(d.changed.context, "Time: 10:0");
        assert_eq!(
            (d.changed.before.as_str(), d.changed.after.as_str()),
            ("0", "5")
        );
    }

    #[test]
    fn appended_messages_do_not_diverge() {
        let prev = request(
            "a",
            Provider::Openai,
            vec![seg(SegmentKind::System, "system[0]", "s")],
        );
        let mut cur = prev.clone();
        cur.segments
            .push(seg(SegmentKind::Message, "messages[0]", "hi"));
        assert!(diverge(&prev, &cur).is_none());
        assert!(diverge(&cur, &prev).is_none());
    }
}
