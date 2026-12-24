//! Text as Angular or TypeScript reads it, with its positions in the source.

use std::ops::Range;

use crate::Span;

/// A run of the text, either copied from the source or standing for all of `source`: the
/// character of a reference or an escape sequence, the value of a `${}`.
#[derive(Clone, Copy, Debug)]
struct Segment {
    text_start: u32,
    source: Span,
    is_copied: bool,
}

/// A replacement in a [`SourceText`], an insertion when the range is empty.
#[derive(Debug)]
pub(crate) struct Edit {
    pub(crate) range: Range<usize>,
    pub(crate) text: String,
}

/// Text decoded from the source: `a &amp;&amp; b` in an attribute is `a && b`.
#[derive(Debug, Default)]
pub(crate) struct SourceText {
    pub(crate) text: String,
    segments: Vec<Segment>,
}

impl SourceText {
    /// The text at `span` of `source`, its character references decoded when `decode` is set.
    pub(crate) fn read(source: &str, span: Span, decode: bool) -> Self {
        let mut read = Self::default();
        let raw = span.slice(source);
        let within = |start, end| Span::new(span.start + offset(start), span.start + offset(end));
        let mut copied = 0;
        if decode {
            for (at, _) in raw.match_indices('&') {
                if at < copied {
                    continue;
                }
                let Some((character, length)) = raw.get(at..).and_then(character_reference) else {
                    continue;
                };
                read.copy(source, within(copied, at));
                read.replace(within(at, at + length), character.encode_utf8(&mut [0; 4]));
                copied = at + length;
            }
        }
        read.copy(source, within(copied, raw.len()));
        read
    }

    /// The text after `edits`, which are in order and do not overlap.
    pub(crate) fn edited(&self, edits: &[Edit]) -> Self {
        let mut edited = Self::default();
        let mut copied = 0;
        for Edit { range, text } in edits {
            let (start, end) = (offset(range.start), offset(range.end));
            edited.append(self, copied..start);
            let source = if range.is_empty() && start > 0 {
                Span::empty(self.source_span(start - 1, start).end)
            } else {
                self.source_span(start, end)
            };
            edited.replace(source, text);
            copied = end;
        }
        edited.append(self, copied..offset(self.text.len()));
        edited
    }

    /// Appends the part of `other` at `range`.
    fn append(&mut self, other: &Self, range: Range<u32>) {
        let mut start = range.start;
        while start < range.end
            && let Some(segment) = other.segment_at(start)
        {
            let after = other.segments.partition_point(|it| it.text_start <= start);
            let end = other.segments.get(after).map_or(range.end, |it| it.text_start);
            let end = end.min(range.end);
            let text = other.text.get(start as usize..end as usize).unwrap_or_default();
            self.push(other.source_span(start, end), text, segment.is_copied);
            start = end;
        }
    }

    /// Appends what `source` has at `span`.
    pub(crate) fn copy(&mut self, source: &str, span: Span) {
        self.push(span, span.slice(source), true);
    }

    /// Appends `text` for what is at `span` of the source.
    pub(crate) fn replace(&mut self, span: Span, text: &str) {
        self.push(span, text, false);
    }

    fn push(&mut self, source: Span, text: &str, is_copied: bool) {
        if text.is_empty() {
            return;
        }
        self.segments.push(Segment { text_start: offset(self.text.len()), source, is_copied });
        self.text.push_str(text);
    }

    /// Where the text from `start` to `end` is in the source.
    pub(crate) fn source_span(&self, start: u32, end: u32) -> Span {
        let source_start = self.segment_at(start).map_or(0, |segment| {
            if segment.is_copied {
                segment.source.start + (start - segment.text_start)
            } else {
                segment.source.start
            }
        });
        if end <= start {
            return Span::empty(source_start);
        }
        let source_end = self.segment_at(end - 1).map_or(source_start, |segment| {
            if segment.is_copied {
                segment.source.start + (end - segment.text_start)
            } else {
                segment.source.end
            }
        });
        Span::new(source_start, source_end)
    }

    /// Where a change of the text from `start` to `end` is to be made in the source: `None` when
    /// the source does not have that text as it is, in one piece.
    pub(crate) fn editable_span(&self, start: u32, end: u32) -> Option<Span> {
        let within = |at: u32| {
            let segment = self.segment_at(at).filter(|segment| segment.is_copied)?;
            let source_start = segment.source.start + (start - segment.text_start);
            let source_end = segment.source.start + (end - segment.text_start);
            (source_end <= segment.source.end).then(|| Span::new(source_start, source_end))
        };
        // An insertion also has its place after the character before it
        within(start).or_else(|| if start == end { within(start.checked_sub(1)?) } else { None })
    }

    fn segment_at(&self, text_offset: u32) -> Option<&Segment> {
        let after = self.segments.partition_point(|segment| segment.text_start <= text_offset);
        self.segments.get(after.checked_sub(1)?)
    }
}

pub(crate) fn from_oxc(span: oxc_span::Span) -> Span {
    Span::new(span.start, span.end)
}

/// Sources are at most [`crate::limits::SOURCE_BYTES_MAX`] long, which fits.
pub(crate) fn offset(bytes: usize) -> u32 {
    u32::try_from(bytes).unwrap_or(u32::MAX)
}

/// The character reference `text` starts with and its length.
///
/// Numeric references and the names that occur in code. Another name stays as written, which
/// TypeScript then rejects: the expression is reported as not understood, not misread.
fn character_reference(text: &str) -> Option<(char, usize)> {
    const REFERENCE_BYTES_MAX: usize = 12;
    let end = text.bytes().take(REFERENCE_BYTES_MAX).position(|byte| byte == b';')?;
    let name = text.get(1..end)?;
    let character = match name {
        "amp" => '&',
        "lt" => '<',
        "gt" => '>',
        "quot" => '"',
        "apos" => '\'',
        "nbsp" => '\u{a0}',
        _ => {
            let number = name.strip_prefix('#')?;
            let code = match number.strip_prefix(['x', 'X']) {
                Some(hexadecimal) => u32::from_str_radix(hexadecimal, 16).ok()?,
                None => number.parse().ok()?,
            };
            char::from_u32(code)?
        }
    };
    Some((character, end + 1))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_positions_across_references() {
        let source = "x=\"a &amp;&amp; b == &quot;c&quot;\"";
        let read = SourceText::read(source, Span::new(3, offset(source.len()) - 1), true);
        assert_eq!(read.text, "a && b == \"c\"");
        let comparison = read.source_span(5, 13);
        assert_eq!(comparison.slice(source), "b == &quot;c&quot;");
        assert_eq!(read.source_span(2, 4).slice(source), "&amp;&amp;");
    }

    #[test]
    fn keeps_unknown_references_as_written() {
        for source in ["a &unknown; b", "a & b", "&#x110000;", "&;"] {
            let read = SourceText::read(source, Span::new(0, offset(source.len())), true);
            assert_eq!(read.text, source);
        }
    }

    #[test]
    fn leaves_references_alone_without_decoding() {
        let read = SourceText::read("a &amp; b", Span::new(0, 9), false);
        assert_eq!(read.text, "a &amp; b");
    }
}
