//! Finds the pipes in Angular code.
//!
//! Angular has no bitwise or: a `|` outside strings is always a pipe, at the root (`a | p`), in
//! brackets (`f(a | p)`) or in the last branch of a conditional (`a ? b : c | p`).

use std::ops::Range;

/// A run of pipes applied to one operand, as byte ranges of the code.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct PipeRun {
    pub(crate) operand: Range<usize>,
    /// The parentheses around the operand and its pipes, when they hold nothing else.
    pub(crate) parentheses: Option<Range<usize>>,
    pub(crate) pipes: Vec<PipeRange>,
}

impl PipeRun {
    /// From the first `|` to the end of the last pipe.
    pub(crate) fn tail(&self) -> Range<usize> {
        let end = self.pipes.last().map_or(self.operand.end, |pipe| pipe.end);
        self.operand.end..end
    }
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct PipeRange {
    pub(crate) name: Range<usize>,
    pub(crate) arguments: Vec<Range<usize>>,
    pub(crate) end: usize,
}

/// A bracket being read: an operand, then the `|` and `:` of the pipes after it.
#[derive(Debug, Default)]
struct Level {
    open: Option<(usize, u8)>,
    operand_start: usize,
    /// Each `|`, with the `:` that belong to it.
    pipes: Vec<(usize, Vec<usize>)>,
    /// `?` still waiting for their `:`.
    conditionals: usize,
    /// The operand is all the bracket holds so far.
    is_alone: bool,
}

impl Level {
    fn new(open: Option<(usize, u8)>, operand_start: usize) -> Self {
        Self { open, operand_start, is_alone: true, ..Self::default() }
    }

    fn colon(&mut self, at: usize) {
        if self.conditionals > 0 {
            self.conditionals -= 1;
            if self.pipes.is_empty() {
                self.next_operand(at + 1);
            }
        } else if let Some((_, colons)) = self.pipes.last_mut() {
            colons.push(at);
        } else {
            self.next_operand(at + 1);
        }
    }

    fn next_operand(&mut self, start: usize) {
        self.operand_start = start;
        self.is_alone = false;
    }

    /// Ends the operand and its pipes at `end`.
    fn finish(&mut self, code: &str, end: usize, closes: bool) -> Option<PipeRun> {
        let pipes = std::mem::take(&mut self.pipes);
        let (first, _) = pipes.first()?;
        let operand = trim(code, self.operand_start..*first);
        let mut ends = pipes.iter().skip(1).map(|(at, _)| *at).collect::<Vec<_>>();
        ends.push(end);
        let parentheses = self
            .open
            .filter(|(_, bracket)| closes && self.is_alone && *bracket == b'(')
            .map(|(open, _)| open..end + 1);
        let pipes = pipes
            .into_iter()
            .zip(ends)
            .map(|((at, colons), end)| pipe(code, at, &colons, end))
            .collect();
        Some(PipeRun { operand, parentheses, pipes })
    }
}

fn pipe(code: &str, at: usize, colons: &[usize], end: usize) -> PipeRange {
    let mut bounds = vec![at];
    bounds.extend_from_slice(colons);
    bounds.push(end);
    let mut pieces = bounds.windows(2).filter_map(|pair| match pair {
        [start, end] => Some(trim(code, start + 1..*end)),
        _ => None,
    });
    let name = pieces.next().unwrap_or(end..end);
    let arguments = pieces.collect::<Vec<_>>();
    let end = arguments.last().map_or(name.end, |argument| argument.end);
    PipeRange { name, arguments, end }
}

/// The runs of pipes in `code`, outside the arguments of other pipes, in the order they end.
pub(crate) fn find(code: &str) -> Vec<PipeRun> {
    let bytes = code.as_bytes();
    let mut runs = Vec::new();
    let mut outer = Vec::new();
    let mut level = Level::new(None, 0);
    let mut previous = None;
    let mut at = 0;
    while let Some(&byte) = bytes.get(at) {
        let start = at;
        at += 1;
        match byte {
            b'\'' | b'"' | b'`' => at = quoted_end(bytes, start),
            b'/' if previous.is_none_or(precedes_operand) => at = regex_end(bytes, start),
            b'(' | b'[' | b'{' => {
                let inner = Level::new(Some((start, byte)), at);
                outer.push(std::mem::replace(&mut level, inner));
            }
            b')' | b']' | b'}' => {
                runs.extend(level.finish(code, start, true));
                level = outer.pop().unwrap_or_default();
            }
            b',' => {
                runs.extend(level.finish(code, start, false));
                level.next_operand(at);
            }
            b'?' if matches!(bytes.get(at), Some(b'?')) => at += 1,
            b'?' if matches!(bytes.get(at), Some(b'.'))
                && !matches!(bytes.get(at + 1), Some(b'0'..=b'9')) => {}
            b'?' => level.conditionals += 1,
            b':' => level.colon(start),
            b'|' if matches!(bytes.get(at), Some(b'|')) => at += 1,
            b'|' => level.pipes.push((start, Vec::new())),
            _ => {}
        }
        if !byte.is_ascii_whitespace() {
            previous = Some(byte);
        }
    }
    runs.extend(level.finish(code, code.len(), false));
    remove_nested_in_arguments(runs)
}

/// Pipes inside another pipe's argument belong to that argument, which is read on its own.
fn remove_nested_in_arguments(mut runs: Vec<PipeRun>) -> Vec<PipeRun> {
    let tails = runs.iter().map(PipeRun::tail).collect::<Vec<_>>();
    runs.retain(|run| {
        !tails.iter().any(|tail| tail.start < run.operand.start && run.tail().end <= tail.end)
    });
    runs
}

/// A `/` after one of these starts a regular expression, not a division.
pub(crate) fn precedes_operand(byte: u8) -> bool {
    b"(,=:[!&|?{};+-*%<>~^".contains(&byte)
}

pub(crate) fn quoted_end(bytes: &[u8], open: usize) -> usize {
    let quote = bytes.get(open);
    let mut at = open + 1;
    while let Some(byte) = bytes.get(at) {
        at += match byte {
            b'\\' => 2,
            byte if Some(byte) == quote => return at + 1,
            _ => 1,
        };
    }
    bytes.len()
}

pub(crate) fn regex_end(bytes: &[u8], open: usize) -> usize {
    let mut in_class = false;
    let mut at = open + 1;
    while let Some(byte) = bytes.get(at) {
        match byte {
            b'\\' => at += 1,
            b'[' => in_class = true,
            b']' => in_class = false,
            b'/' if !in_class => return at + 1,
            _ => {}
        }
        at += 1;
    }
    bytes.len()
}

fn trim(code: &str, range: Range<usize>) -> Range<usize> {
    let text = code.get(range.clone()).unwrap_or_default();
    let start = range.start + (text.len() - text.trim_start().len());
    start..start + text.trim().len()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn describe(code: &str) -> Vec<String> {
        find(code)
            .iter()
            .map(|run| {
                let pipes = run.pipes.iter().map(|pipe| {
                    let arguments = pipe.arguments.iter().map(|range| &code[range.clone()]);
                    let arguments = arguments.collect::<Vec<_>>().join(", ");
                    format!("{}({arguments})", &code[pipe.name.clone()])
                });
                let pipes = pipes.collect::<Vec<_>>().join(" ");
                let parentheses = if run.parentheses.is_some() { " in parentheses" } else { "" };
                format!("{} -> {pipes}{parentheses}", &code[run.operand.clone()])
            })
            .collect()
    }

    #[test]
    fn finds_pipes_at_every_level() {
        let cases: [(&str, &[&str]); 12] = [
            ("a", &[]),
            ("a || b", &[]),
            ("a | p", &["a -> p()"]),
            ("a | p:1:'x' | q", &["a -> p(1, 'x') q()"]),
            ("!(a | async)", &["a -> async() in parentheses"]),
            ("f(a | p, b)", &["a -> p()"]),
            ("{ k: a | p, l: b | q:1 }", &["a -> p()", "b -> q(1)"]),
            ("a ? b : c | p:'x'", &["c -> p('x')"]),
            ("a ? (b | p:1) : '-'", &["b -> p(1) in parentheses"]),
            ("a | p:(b ? 1 : 2)", &["a -> p((b ? 1 : 2))"]),
            ("a | p:(b | q)", &["a -> p((b | q))"]),
            ("a?.b ?? c | p", &["a?.b ?? c -> p()"]),
        ];
        for (code, expected) in cases {
            assert_eq!(describe(code), expected, "{code}");
        }
    }

    #[test]
    fn ignores_bars_in_strings_and_regular_expressions() {
        for code in ["'a | b'", "\"a | b\"", "`a | b`", r"'\' | b'", "/a|b/.test(c)", "f(/[/|]/)"] {
            assert_eq!(describe(code), Vec::<String>::new(), "{code}");
        }
        assert_eq!(describe("a / b | p"), ["a / b -> p()"]);
    }

    #[test]
    fn survives_malformed_code() {
        for code in ["|", "a |", ")", "a | : :", "'", "/", "((|", "?:|:"] {
            find(code);
        }
    }
}
