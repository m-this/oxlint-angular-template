//! Whether Angular's compiler reads an expression.
//!
//! Follows the lexer and the parser of @angular/compiler 22.3.4 up to their first error, and
//! gives their message for it. They accept both less than TypeScript (no `new`, no assignment in
//! a binding) and more (pipes, names TypeScript reserves).

use std::ops::Range;

use crate::{
    Span,
    limits::EXPRESSION_BYTES_MAX,
    source_text::{SourceText, offset},
};

mod lexer;
mod parser;

/// What the compiler reads an expression as.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExpressionKind {
    /// Between `{{` and `}}`.
    Interpolation,
    /// The value of a `[property]`.
    Binding,
    /// A parameter of a block, the value of a `@let` or what an ICU message depends on.
    Block,
    /// The statements of an `(event)`.
    Action,
    /// The value of a `*directive`.
    TemplateBindings,
}

/// Why the compiler refuses an expression, in its words.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExpressionError {
    pub message: String,
    /// Where it stopped, or the whole expression when that is at its end.
    pub span: Span,
}

/// An error at `range` of the text, or at its end.
#[derive(Debug, PartialEq, Eq)]
struct TextError {
    message: String,
    range: Option<Range<usize>>,
}

/// Checks the expression at `span` of `source`.
///
/// One longer than [`EXPRESSION_BYTES_MAX`], or with a reference that is not decoded here, passes.
///
/// # Errors
/// When Angular's compiler reports one.
pub fn check_expression(
    source: &str,
    span: Span,
    kind: ExpressionKind,
) -> Result<(), ExpressionError> {
    if (span.end - span.start) as usize > EXPRESSION_BYTES_MAX {
        return Ok(());
    }
    // Elsewhere, Angular decodes character references first
    let decode = kind != ExpressionKind::Block;
    let code = SourceText::read(source, span, decode);
    if decode && has_named_reference(&code.text) {
        return Ok(());
    }
    check(&code.text, kind).map_err(|error| ExpressionError {
        message: error.message,
        span: error.range.map_or_else(
            || Some(trim(source, span)).filter(|trimmed| !trimmed.is_empty()).unwrap_or(span),
            |range| code.source_span(offset(range.start), offset(range.end)),
        ),
    })
}

fn check(text: &str, kind: ExpressionKind) -> Result<(), TextError> {
    let whole = |message: &str| Err(TextError { message: message.to_owned(), range: None });
    if kind == ExpressionKind::TemplateBindings {
        return parser::check_template_bindings(text);
    }
    let code = text.get(..comment_start(text)).unwrap_or(text);
    if kind == ExpressionKind::Interpolation {
        // The compiler shows `{{ don&#39;t }}` as it is: the `}}` is in a string
        if !has_interpolation_end(&format!("{text}}}}}")) {
            return Ok(());
        }
        if text.trim().is_empty() {
            return whole("Blank expressions are not allowed in interpolated strings");
        }
        if code.trim().is_empty() {
            return whole("Interpolation expression cannot only contain a comment");
        }
    } else if text.starts_with("{{") && has_interpolation_end(text) {
        return whole("Got interpolation ({{}}) where expression was expected");
    }
    parser::check_statements(code, kind == ExpressionKind::Action)
}

/// Where the `//` comment of `text` starts, or its end.
fn comment_start(text: &str) -> usize {
    let bytes = text.as_bytes();
    let mut quote = None;
    let mut at = 0;
    while let Some(&byte) = bytes.get(at) {
        match byte {
            b'\\' => at += 1,
            b'/' if quote.is_none() && bytes.get(at + 1) == Some(&b'/') => return at,
            _ if quote == Some(byte) => quote = None,
            b'"' | b'\'' | b'`' if quote.is_none() => quote = Some(byte),
            _ => {}
        }
        at += 1;
    }
    text.len()
}

/// Whether `text` has a `}}` outside of strings.
fn has_interpolation_end(text: &str) -> bool {
    let mut quote = None;
    let mut is_escaped = false;
    for (at, character) in text.char_indices() {
        let is_quote = matches!(character, '"' | '\'' | '`') && !is_escaped;
        if is_quote && quote.is_none_or(|open| open == character) {
            quote = if quote.is_none() { Some(character) } else { None };
        } else if quote.is_none() {
            let rest = text.get(at..).unwrap_or_default();
            if rest.starts_with("}}") {
                return true;
            }
            if rest.starts_with("//") {
                return rest.contains("}}");
            }
        }
        is_escaped = character == '\\' && !is_escaped;
    }
    false
}

/// Whether a reference such as `&eacute;` is left in decoded text.
fn has_named_reference(text: &str) -> bool {
    text.match_indices('&').any(|(at, _)| {
        let rest = text.get(at + 1..).unwrap_or_default();
        let after = rest.trim_start_matches(|character: char| character.is_ascii_alphanumeric());
        after.len() < rest.len() && after.starts_with(';')
    })
}

pub(crate) fn trim(source: &str, span: Span) -> Span {
    let text = span.slice(source);
    let leading = text.len() - text.trim_start().len();
    let trailing = text.len() - text.trim_end().len();
    let end = span.end - offset(trailing);
    Span::new((span.start + offset(leading)).min(end), end)
}

#[cfg(test)]
#[path = "expression_tests.rs"]
mod tests;
