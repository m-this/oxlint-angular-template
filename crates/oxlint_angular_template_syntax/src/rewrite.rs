//! Turns Angular code TypeScript does not parse into code it does, with the same meaning.
//!
//! - ``{ `a b`: c }``: a key can be a template literal without `${}`.
//! - `delete(a)`, `class`: names reserved in TypeScript only are properties of the component.
//! - `a ?? b || c` needs no parentheses: `??` binds tighter.
//! - A string can go over several lines.

use std::ops::Range;

use crate::{
    pipes::{precedes_operand, quoted_end, regex_end},
    source_text::{Edit, SourceText},
};

/// Reserved in TypeScript, but not in Angular.
const RESERVED: [&str; 25] = [
    "break", "case", "catch", "class", "const", "continue", "debugger", "default", "delete", "do",
    "enum", "export", "extends", "finally", "for", "function", "import", "new", "return", "super",
    "switch", "throw", "try", "while", "with",
];

pub(crate) fn rewrite(code: SourceText) -> SourceText {
    let mut edits = Scanner::new(&code.text).edits();
    if edits.is_empty() {
        return code;
    }
    // Where both start, a parenthesis is around the name
    edits.sort_by_key(|edit| (edit.range.start, edit.text != "("));
    code.edited(&edits)
}

/// The operands of `||` and `&&` being read in a bracket.
#[derive(Debug, Default)]
struct Level {
    is_brace: bool,
    operand_start: usize,
    /// Where the first operand of a `??` starts.
    coalescing_start: Option<usize>,
    coalescings: Vec<Range<usize>>,
    has_logical: bool,
}

struct Scanner<'c> {
    code: &'c str,
    outer: Vec<Level>,
    level: Level,
    edits: Vec<Edit>,
}

impl<'c> Scanner<'c> {
    fn new(code: &'c str) -> Self {
        Self { code, outer: Vec::new(), level: Level::default(), edits: Vec::new() }
    }

    fn edits(mut self) -> Vec<Edit> {
        let bytes = self.code.as_bytes();
        // Where the last token ended
        let mut before = 0;
        let mut at = 0;
        while let Some(&byte) = bytes.get(at) {
            let start = at;
            at = self.token_end(start, before);
            let token = self.code.get(start..at).unwrap_or_default();
            match token {
                "(" | "[" | "{" => {
                    let inner =
                        Level { is_brace: token == "{", operand_start: at, ..Level::default() };
                    self.outer.push(std::mem::replace(&mut self.level, inner));
                }
                ")" | "]" | "}" => {
                    self.end_clause(start, at);
                    self.level = self.outer.pop().unwrap_or_default();
                }
                "??" => {
                    let operand = self.level.operand_start;
                    self.level.coalescing_start.get_or_insert(operand);
                }
                "||" | "&&" => {
                    self.level.has_logical = true;
                    self.end_operand(start, at);
                }
                "," | ";" | ":" | "?" | "|" | "=" | "=>" | "??=" | "||=" | "&&=" => {
                    self.end_clause(start, at);
                }
                _ if matches!(byte, b'"' | b'\'') => self.line_breaks(start..at),
                _ if byte == b'`' => self.template_literal(start..at, before),
                _ if RESERVED.contains(&token) => self.reserved_name(start..at, before),
                _ => {}
            }
            if !byte.is_ascii_whitespace() {
                before = at;
            }
        }
        self.end_clause(self.code.len(), self.code.len());
        self.edits
    }

    fn token_end(&self, start: usize, before: usize) -> usize {
        const OPERATORS: [&str; 14] = [
            "??=", "||=", "&&=", "===", "!==", "??", "||", "&&", "==", "!=", "<=", ">=", "=>", "?.",
        ];
        let bytes = self.code.as_bytes();
        let rest = bytes.get(start..).unwrap_or_default();
        match rest.first() {
            Some(b'"' | b'\'' | b'`') => return quoted_end(bytes, start),
            Some(b'/') if self.last_byte(before).is_none_or(precedes_operand) => {
                return regex_end(bytes, start);
            }
            Some(byte) if is_name(*byte) => {
                let length = rest.iter().position(|byte| !is_name(*byte));
                return length.map_or(bytes.len(), |length| start + length);
            }
            _ => {}
        }
        let operator = OPERATORS.iter().find(|operator| rest.starts_with(operator.as_bytes()));
        start + operator.map_or(1, |operator| operator.len())
    }

    /// The last byte of the code up to `end`, where a token ends.
    fn last_byte(&self, end: usize) -> Option<u8> {
        self.code.as_bytes().get(end.checked_sub(1)?).copied()
    }

    fn end_operand(&mut self, end: usize, next: usize) {
        if let Some(start) = self.level.coalescing_start.take() {
            self.level.coalescings.push(start..end);
        }
        self.level.operand_start = next;
    }

    fn end_clause(&mut self, end: usize, next: usize) {
        self.end_operand(end, next);
        let coalescings = std::mem::take(&mut self.level.coalescings);
        if std::mem::take(&mut self.level.has_logical) {
            for coalescing in coalescings {
                let text = self.code.get(coalescing.clone()).unwrap_or_default();
                let start = coalescing.end - text.trim_start().len();
                let end = coalescing.start + text.trim_end().len();
                self.edits.push(Edit { range: start..start, text: "(".to_owned() });
                self.edits.push(Edit { range: end..end, text: ")".to_owned() });
            }
        }
    }

    /// Whether a name or a string between `before` and `end` is where an object has its keys.
    fn is_in_key_place(&self, before: usize) -> bool {
        self.level.is_brace && matches!(self.last_byte(before), Some(b'{' | b','))
    }

    fn next_byte(&self, end: usize) -> Option<u8> {
        self.code.get(end..)?.trim_start().bytes().next()
    }

    fn reserved_name(&mut self, name: Range<usize>, before: usize) {
        let before_name = self.code.get(..before).unwrap_or_default();
        if before_name.ends_with('.') && !before_name.ends_with("...") {
            return;
        }
        let mut text = "this.".to_owned();
        if self.is_in_key_place(before) {
            match self.next_byte(name.end) {
                Some(b':') => return,
                Some(b',' | b'}') => {
                    text = format!("{}: this.", self.code.get(name.clone()).unwrap_or_default());
                }
                _ => {}
            }
        }
        self.edits.push(Edit { range: name.start..name.start, text });
    }

    fn template_literal(&mut self, literal: Range<usize>, before: usize) {
        let text = self.code.get(literal.clone()).unwrap_or_default();
        let is_key = self.is_in_key_place(before) && self.next_byte(literal.end) == Some(b':');
        let has_interpolation = text.match_indices("${").any(|(at, _)| {
            let before = text.get(..at).unwrap_or_default();
            (before.len() - before.trim_end_matches('\\').len()).is_multiple_of(2)
        });
        if !is_key || has_interpolation || text.len() < 2 {
            return;
        }
        let quotes = [literal.start, literal.end - 1];
        self.edits.extend(quotes.map(|at| Edit { range: at..at + 1, text: "\"".to_owned() }));
        self.escape(literal.clone(), '"', "\\\"");
        self.line_breaks(literal);
    }

    fn line_breaks(&mut self, literal: Range<usize>) {
        self.escape(literal.clone(), '\n', "\\n");
        self.escape(literal, '\r', "\\r");
    }

    /// Replaces each `character` in `literal` that no `\` is before.
    fn escape(&mut self, literal: Range<usize>, character: char, escaped: &str) {
        let text = self.code.get(literal.clone()).unwrap_or_default();
        let mut is_escaped = false;
        for (at, found) in text.char_indices() {
            if found == character && !is_escaped {
                let start = literal.start + at;
                self.edits.push(Edit { range: start..start + 1, text: escaped.to_owned() });
            }
            is_escaped = found == '\\' && !is_escaped;
        }
    }
}

fn is_name(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'$') || !byte.is_ascii()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Span, source_text::offset};

    fn rewritten(code: &str) -> String {
        rewrite(SourceText::read(code, Span::new(0, offset(code.len())), false)).text
    }

    #[test]
    fn rewrites_what_typescript_does_not_parse() {
        let cases = [
            ("{ `a b`: c, `d` : `e` }", r#"{ "a b": c, "d" : `e` }"#),
            (r#"{ `it's "x"`: c }"#, r#"{ "it's \"x\"": c }"#),
            (r"{ `a\${b}`: c }", r#"{ "a\${b}": c }"#),
            ("delete(a)", "this.delete(a)"),
            ("f(class, [...new])", "f(this.class, [...this.new])"),
            ("{ class: default, new, a: 1 }", "{ class: this.default, new: this.new, a: 1 }"),
            ("a ? class : default", "a ? this.class : this.default"),
            ("a ?? b || c", "(a ?? b) || c"),
            ("a && b ?? c ?? d | p", "a && (b ?? c ?? d) | p"),
            ("f(a || class ?? b, c ?? d)", "f(a || (this.class ?? b), c ?? d)"),
            ("a = b ?? c || d", "a = (b ?? c) || d"),
            ("a ?? b ? c || d : e", "a ?? b ? c || d : e"),
            ("'a\nb' + \"\r\n\"", r#"'a\nb' + "\r\n""#),
        ];
        for (code, expected) in cases {
            assert_eq!(rewritten(code), expected, "{code}");
        }
    }

    #[test]
    fn keeps_the_rest() {
        for code in [
            "a.delete(b)?.class",
            "{ class: 1, 'new': 2 }",
            "`a b` + `${class}`",
            "'class ?? a || b'",
            "/class/.test(a)",
            "classes + $new + new_ + énew",
            "(a ?? b) || c",
            "a ??= b || c",
            "typeof a in b",
            "{ `a${b}`: c }",
            r"{ `a\\${b}`: c }",
        ] {
            assert_eq!(rewritten(code), code);
        }
    }

    #[test]
    fn survives_malformed_code() {
        for code in ["", "`", "{`", "{ `:", "}}", "??||", "{class", "...", "'\\", "|| ??)"] {
            rewritten(code);
        }
    }
}
