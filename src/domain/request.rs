//! Provider-neutral model of one recorded request, as the cache sees it.

/// Which API family produced a request. It decides how caching works.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Provider {
    /// Explicit `cache_control` breakpoints (Anthropic Messages API).
    Anthropic,
    /// Automatic prefix caching (OpenAI Chat Completions, Responses and compatible APIs).
    Openai,
}

/// Where a segment sits in the prompt.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SegmentKind {
    Tool,
    System,
    Message,
}

/// How long a cache entry written at a breakpoint lives. Longer entries cost more to write.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CacheTtl {
    /// The default `ephemeral` entry.
    #[default]
    FiveMinutes,
    /// `cache_control.ttl = "1h"`.
    OneHour,
}

/// One block of the prompt, in the order the provider renders it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Segment {
    pub kind: SegmentKind,
    /// Path into the request body, for example `system[0]` or `messages[2].content[1]`.
    pub label: String,
    /// The bytes this block contributes to the prompt: raw text for text blocks,
    /// canonical JSON otherwise.
    pub text: String,
    /// Set when the block carries a cache breakpoint, with the lifetime it asks for.
    pub breakpoint: Option<CacheTtl>,
    /// Tool name, set for `SegmentKind::Tool`.
    pub tool_name: Option<String>,
}

/// Where a recorded request starts in its file: 1-based line, and 1-based column in UTF-16
/// code units (the unit editors and SARIF viewers count in).
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
pub struct Position {
    pub line: usize,
    pub column: usize,
}

impl Default for Position {
    fn default() -> Self {
        Self { line: 1, column: 1 }
    }
}

/// A recorded request, reduced to what decides prompt caching.
#[derive(Debug, Clone, PartialEq)]
pub struct Request {
    /// Stable reference such as `fixtures/a.jsonl#3`.
    pub id: String,
    /// Where the request starts in its file.
    pub position: Position,
    pub provider: Provider,
    pub model: String,
    pub segments: Vec<Segment>,
}

impl Request {
    /// Byte offset of the start of every segment, plus the total length at the end.
    pub fn offsets(&self) -> Vec<usize> {
        let mut out = Vec::with_capacity(self.segments.len() + 1);
        let mut pos = 0;
        out.push(0);
        for seg in &self.segments {
            pos += seg.text.len();
            out.push(pos);
        }
        out
    }

    /// Total prompt length in bytes.
    pub fn len(&self) -> usize {
        self.segments.iter().map(|s| s.text.len()).sum()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Byte offset where the stable region (tools and system) ends.
    pub fn system_region_end(&self) -> usize {
        let offsets = self.offsets();
        let count = self
            .segments
            .iter()
            .take_while(|s| s.kind != SegmentKind::Message)
            .count();
        offsets[count]
    }

    /// End offsets of every segment that carries a breakpoint.
    pub fn breakpoint_ends(&self) -> Vec<usize> {
        let offsets = self.offsets();
        self.segments
            .iter()
            .enumerate()
            .filter(|(_, s)| s.breakpoint.is_some())
            .map(|(i, _)| offsets[i + 1])
            .collect()
    }

    /// End offset of the last breakpoint that asks for a 1-hour entry, if any.
    pub fn last_one_hour_end(&self) -> Option<usize> {
        let offsets = self.offsets();
        self.segments
            .iter()
            .enumerate()
            .filter(|(_, s)| s.breakpoint == Some(CacheTtl::OneHour))
            .map(|(i, _)| offsets[i + 1])
            .max()
    }

    pub fn has_breakpoints(&self) -> bool {
        self.segments.iter().any(|s| s.breakpoint.is_some())
    }

    pub fn tool_names(&self) -> Vec<&str> {
        self.segments
            .iter()
            .filter_map(|s| s.tool_name.as_deref())
            .collect()
    }

    pub fn segments_of(&self, kind: SegmentKind) -> impl Iterator<Item = (usize, &Segment)> {
        self.segments
            .iter()
            .enumerate()
            .filter(move |(_, s)| s.kind == kind)
    }

    /// The first message segment, used to tell whether two requests share a conversation.
    pub fn first_message(&self) -> Option<&Segment> {
        self.segments_of(SegmentKind::Message)
            .map(|(_, s)| s)
            .next()
    }

    /// Index of the segment containing a byte offset.
    pub fn segment_at(&self, offset: usize) -> Option<usize> {
        let offsets = self.offsets();
        (0..self.segments.len()).find(|&i| offset >= offsets[i] && offset < offsets[i + 1])
    }
}

#[cfg(test)]
pub(crate) mod test_support {
    use super::*;

    pub fn seg(kind: SegmentKind, label: &str, text: &str) -> Segment {
        Segment {
            kind,
            label: label.to_string(),
            text: text.to_string(),
            breakpoint: None,
            tool_name: None,
        }
    }

    pub fn tool(name: &str) -> Segment {
        Segment {
            kind: SegmentKind::Tool,
            label: format!("tools[{name}]"),
            text: format!("{{\"name\":\"{name}\"}}"),
            breakpoint: None,
            tool_name: Some(name.to_string()),
        }
    }

    pub fn request(id: &str, provider: Provider, segments: Vec<Segment>) -> Request {
        Request {
            id: id.to_string(),
            position: Position::default(),
            provider,
            model: "claude-sonnet-5-5".to_string(),
            segments,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::test_support::*;
    use super::*;

    #[test]
    fn offsets_and_regions() {
        let r = request(
            "r",
            Provider::Anthropic,
            vec![
                tool("a"),
                seg(SegmentKind::System, "system[0]", "hello"),
                seg(SegmentKind::Message, "messages[0]", "hi"),
            ],
        );
        assert_eq!(r.offsets(), vec![0, 12, 17, 19]);
        assert_eq!(r.system_region_end(), 17);
        assert_eq!(r.segment_at(13), Some(1));
        assert_eq!(r.segment_at(19), None);
        assert_eq!(r.tool_names(), vec!["a"]);
    }
}
