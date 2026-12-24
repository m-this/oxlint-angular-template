//! Code as TypeScript reads it, with its positions in the template.

use crate::Span;

/// A run of the text, either copied from the template or decoded from one character reference.
#[derive(Clone, Copy, Debug)]
struct Segment {
    text_start: u32,
    source: Span,
    is_reference: bool,
}

/// Text decoded from the template: `a &amp;&amp; b` in an attribute is `a && b`.
#[derive(Debug)]
pub(crate) struct SourceText {
    pub(crate) text: String,
    segments: Vec<Segment>,
}

impl SourceText {
    /// The text at `span` of `source`, its character references decoded when `decode` is set.
    pub(crate) fn read(source: &str, span: Span, decode: bool) -> Self {
        let mut read = Self { text: String::new(), segments: Vec::new() };
        let raw = span.slice(source);
        let mut copied = 0;
        if decode {
            for (at, _) in raw.match_indices('&') {
                if at < copied {
                    continue;
                }
                let Some((character, length)) = raw.get(at..).and_then(character_reference) else {
                    continue;
                };
                read.push(raw, copied..at, span.start, None);
                read.push(raw, at..at + length, span.start, Some(character));
                copied = at + length;
            }
        }
        read.push(raw, copied..raw.len(), span.start, None);
        read
    }

    fn push(
        &mut self,
        raw: &str,
        range: std::ops::Range<usize>,
        base: u32,
        reference: Option<char>,
    ) {
        if range.is_empty() {
            return;
        }
        self.segments.push(Segment {
            text_start: offset(self.text.len()),
            source: Span::new(base + offset(range.start), base + offset(range.end)),
            is_reference: reference.is_some(),
        });
        match reference {
            Some(character) => self.text.push(character),
            None => self.text.push_str(raw.get(range).unwrap_or_default()),
        }
    }

    /// Where the text from `start` to `end` is in the template.
    pub(crate) fn source_span(&self, start: u32, end: u32) -> Span {
        let source_start = self.segment_at(start).map_or(0, |segment| {
            if segment.is_reference {
                segment.source.start
            } else {
                segment.source.start + (start - segment.text_start)
            }
        });
        if end <= start {
            return Span::empty(source_start);
        }
        let source_end = self.segment_at(end - 1).map_or(source_start, |segment| {
            if segment.is_reference {
                segment.source.end
            } else {
                segment.source.start + (end - segment.text_start)
            }
        });
        Span::new(source_start, source_end)
    }

    fn segment_at(&self, text_offset: u32) -> Option<&Segment> {
        let after = self.segments.partition_point(|segment| segment.text_start <= text_offset);
        self.segments.get(after.checked_sub(1)?)
    }
}

/// Sources are at most [`crate::limits::SOURCE_BYTES_MAX`] long, which fits.
fn offset(bytes: usize) -> u32 {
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
