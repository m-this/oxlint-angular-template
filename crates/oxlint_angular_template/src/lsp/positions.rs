use lsp_types::{Position, Range};
use oxlint_angular_template_linter::Diagnostic;

/// The positions of some offsets in a source, as the protocol counts them: from 0, in UTF-16
/// code units, on lines that end with `\n`, `\r\n` or `\r`.
#[derive(Debug)]
pub(super) struct Positions(Vec<(u32, Position)>);

impl Positions {
    /// Reads the source once, however many diagnostics there are on a line.
    pub(super) fn new(source: &str, diagnostics: &[Diagnostic]) -> Self {
        let spans = diagnostics.iter().map(|diagnostic| diagnostic.span);
        let mut offsets = spans.flat_map(|span| [span.start, span.end]).collect::<Vec<_>>();
        offsets.sort_unstable();
        offsets.dedup();

        let mut positions = Vec::with_capacity(offsets.len());
        let mut offsets = offsets.into_iter().peekable();
        let mut position = Position::new(0, 0);
        let mut characters = source.char_indices().peekable();
        while let Some((index, character)) = characters.next() {
            while let Some(offset) = offsets.next_if(|offset| *offset as usize <= index) {
                positions.push((offset, position));
            }
            if offsets.peek().is_none() {
                break;
            }
            let is_followed_by_line_feed = characters.peek().is_some_and(|(_, next)| *next == '\n');
            match character {
                '\n' => position = Position::new(position.line + 1, 0),
                '\r' if !is_followed_by_line_feed => {
                    position = Position::new(position.line + 1, 0);
                }
                character => position.character += if character > '\u{FFFF}' { 2 } else { 1 },
            }
        }
        positions.extend(offsets.map(|offset| (offset, position)));
        Self(positions)
    }

    /// The range of a span of one of the diagnostics.
    pub(super) fn range(&self, diagnostic: &Diagnostic) -> Range {
        Range::new(self.position(diagnostic.span.start), self.position(diagnostic.span.end))
    }

    fn position(&self, offset: u32) -> Position {
        let index = self.0.partition_point(|(known, _)| *known < offset);
        self.0.get(index).map_or_else(Position::default, |(_, position)| *position)
    }
}

#[cfg(test)]
mod tests {
    use oxlint_angular_template_linter::{Config, Linter};

    use super::*;

    fn ranges(source: &str) -> Vec<Range> {
        let linter = Linter::new(Config::recommended().unwrap());
        let diagnostics = linter.lint_template(source);
        let positions = Positions::new(source, &diagnostics);
        diagnostics.iter().map(|diagnostic| positions.range(diagnostic)).collect()
    }

    fn range(line: u32, start: u32, end: u32) -> Range {
        Range::new(Position::new(line, start), Position::new(line, end))
    }

    #[test]
    fn counts_utf_16_code_units() {
        assert_eq!(ranges("é{{ a == b }}"), [range(0, 4, 10)]);
        assert_eq!(ranges("😀{{ a == '😀' }}"), [range(0, 5, 14)]);
    }

    #[test]
    fn ends_lines_as_the_protocol_does() {
        for separator in ["\n", "\r\n", "\r"] {
            let source = format!("é{separator}{separator}{{{{ a == b }}}}{{{{ c == d }}}}");
            assert_eq!(ranges(&source), [range(2, 3, 9), range(2, 15, 21)], "{separator:?}");
        }
    }

    #[test]
    fn reaches_the_end_of_the_source() {
        let source = "a {{ a == b";
        for range in ranges(source) {
            assert!(range.end <= Position::new(0, 11), "{range:?}");
        }
    }
}
