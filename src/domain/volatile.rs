//! Detection of content that changes on every call: timestamps, dates, ids.

use std::sync::LazyLock;

use regex::Regex;

/// The kind of volatile value found.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum VolatileKind {
    Timestamp,
    Date,
    Uuid,
    EpochSeconds,
    HexId,
    PrefixedId,
}

impl VolatileKind {
    pub fn describe(self) -> &'static str {
        match self {
            Self::Timestamp => "timestamp",
            Self::Date => "date",
            Self::Uuid => "UUID",
            Self::EpochSeconds => "Unix epoch",
            Self::HexId => "hex id",
            Self::PrefixedId => "request id",
        }
    }
}

/// A volatile value at a byte range of the whole prompt.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VolatileMatch {
    pub kind: VolatileKind,
    pub start: usize,
    pub end: usize,
    pub text: String,
}

impl VolatileMatch {
    pub fn contains(&self, offset: usize) -> bool {
        offset >= self.start && offset < self.end
    }
}

static PATTERNS: LazyLock<Vec<(VolatileKind, Regex)>> = LazyLock::new(|| {
    let table = [
        (
            VolatileKind::Timestamp,
            r"\b\d{4}-\d{2}-\d{2}[T ]\d{2}:\d{2}(?::\d{2}(?:\.\d+)?)?(?:Z|[+-]\d{2}:?\d{2})?",
        ),
        (VolatileKind::Date, r"\b\d{4}-\d{2}-\d{2}\b"),
        (
            VolatileKind::Uuid,
            r"(?i)\b[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}\b",
        ),
        (VolatileKind::EpochSeconds, r"\b1[6-9]\d{8}(?:\d{3})?\b"),
        (VolatileKind::HexId, r"\b[0-9a-f]{24,}\b"),
        (
            VolatileKind::PrefixedId,
            r"\b(?:req|msg|chatcmpl|run|trace|sess|session)[_-][A-Za-z0-9]{10,}\b",
        ),
    ];
    table
        .into_iter()
        // The patterns are constants; a failure here is a programming error caught by tests.
        .map(|(kind, pattern)| (kind, Regex::new(pattern).expect("valid volatile pattern")))
        .collect()
});

/// Find volatile values in `text`, which starts at byte `base` of the prompt.
/// Overlapping matches keep the earliest and, at the same start, the longest.
pub fn find_volatile(text: &str, base: usize) -> Vec<VolatileMatch> {
    let mut found: Vec<VolatileMatch> = PATTERNS
        .iter()
        .flat_map(|(kind, re)| {
            re.find_iter(text).map(move |m| VolatileMatch {
                kind: *kind,
                start: base + m.start(),
                end: base + m.end(),
                text: m.as_str().to_string(),
            })
        })
        .collect();
    found.sort_by(|a, b| a.start.cmp(&b.start).then(b.end.cmp(&a.end)));
    let mut out: Vec<VolatileMatch> = Vec::with_capacity(found.len());
    for m in found {
        if out.last().is_none_or(|last| m.start >= last.end) {
            out.push(m);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kinds(text: &str) -> Vec<VolatileKind> {
        find_volatile(text, 0).into_iter().map(|m| m.kind).collect()
    }

    #[test]
    fn finds_each_kind() {
        assert_eq!(
            kinds("now 2026-11-30T10:00:00Z"),
            vec![VolatileKind::Timestamp]
        );
        assert_eq!(kinds("today is 2026-11-30."), vec![VolatileKind::Date]);
        assert_eq!(
            kinds("id 123e4567-e89b-12d3-a456-426614174000"),
            vec![VolatileKind::Uuid]
        );
        assert_eq!(kinds("ts=1764496800"), vec![VolatileKind::EpochSeconds]);
        assert_eq!(
            kinds("trace 4bf92f3577b34da6a3ce929d0e0e4736"),
            vec![VolatileKind::HexId]
        );
        assert_eq!(kinds("req_011CUu7kq2xYz"), vec![VolatileKind::PrefixedId]);
    }

    #[test]
    fn timestamp_wins_over_date_and_offsets_are_absolute() {
        let m = find_volatile("at 2026-11-30 10:00", 100);
        assert_eq!(m.len(), 1);
        assert_eq!(m[0].kind, VolatileKind::Timestamp);
        assert_eq!((m[0].start, m[0].end), (103, 119));
    }

    #[test]
    fn plain_prose_is_clean() {
        assert!(kinds("You are a helpful assistant. Answer in 3 sentences.").is_empty());
    }
}
