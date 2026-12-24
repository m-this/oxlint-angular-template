//! The text of a string TypeScript builds from literals and constants, without running it.

use std::{collections::HashMap, rc::Rc};

use oxc_ast::ast::{
    BinaryOperator, BindingIdentifier, Declaration, Expression, Program, Statement,
    TemplateLiteral, VariableDeclarationKind,
};
use oxc_ast_visit::Visit;
use oxc_span::GetSpan;

use crate::{
    Span,
    limits::{CONSTANT_CHAIN_MAX, SOURCE_BYTES_MAX},
    source_text::{SourceText, from_oxc, offset},
};

/// A string with its positions in the file.
#[derive(Debug, Default)]
pub(crate) struct StaticText {
    pub(crate) text: SourceText,
    /// Where `text` has a placeholder for a value that is not known.
    pub(crate) holes: Vec<Span>,
    /// The literals `text` is copied from, with their quote. None is inside another one.
    literals: Vec<(Span, char)>,
    /// The expression behind each kind of placeholder.
    unknown: Vec<Span>,
}

/// Evaluates strings in one file.
#[derive(Debug)]
pub(crate) struct Evaluator<'p, 'a> {
    source: &'p str,
    program: &'p Program<'a>,
    constants: Option<HashMap<&'p str, Constant<'p, 'a>>>,
    /// How many more bytes of values can be inserted: constants made of constants grow fast.
    budget_bytes: usize,
}

#[derive(Debug)]
enum Constant<'p, 'a> {
    Initializer(&'p Expression<'a>),
    /// `None` when it is unknown, or being evaluated.
    Value(Option<Rc<str>>),
}

impl<'p, 'a> Evaluator<'p, 'a> {
    pub(crate) fn new(source: &'p str, program: &'p Program<'a>) -> Self {
        Self { source, program, constants: None, budget_bytes: SOURCE_BYTES_MAX }
    }

    /// The text of `expression`, or `None` when nothing of it is known.
    pub(crate) fn text(&mut self, expression: &Expression<'a>) -> Option<StaticText> {
        let mut text = StaticText::default();
        self.append(expression, &mut text)?;
        (!text.is_unknown()).then_some(text)
    }

    /// `None` for an escape sequence TypeScript does not accept.
    fn append(&mut self, expression: &Expression<'a>, to: &mut StaticText) -> Option<()> {
        match expression.get_inner_expression() {
            Expression::StringLiteral(literal) => {
                let inside_quotes = Span::new(literal.span.start + 1, literal.span.end - 1);
                let quote = self.source.get(literal.span.start as usize..)?.chars().next()?;
                to.literals.push((from_oxc(literal.span), quote));
                cook(self.source, inside_quotes, &mut to.text)?;
            }
            Expression::TemplateLiteral(literal) => {
                to.literals.push((from_oxc(literal.span), '`'));
                let mut expressions = literal.expressions.iter();
                let mut end = None;
                for quasi in &literal.quasis {
                    if let Some(start) = end
                        && let Some(expression) = expressions.next()
                    {
                        let value = self.value(expression, 0);
                        self.insert(value, expression, Span::new(start, quasi.span.start), to);
                    }
                    cook(self.source, from_oxc(quasi.span), &mut to.text)?;
                    end = Some(quasi.span.end);
                }
            }
            Expression::BinaryExpression(sum) if sum.operator == BinaryOperator::Addition => {
                self.append(&sum.left, to)?;
                self.append(&sum.right, to)?;
            }
            expression => {
                // Numbers may be added to one another before they are part of a string
                let value = self.value(expression, 0);
                let text = value.filter(|text| !text.bytes().all(|byte| byte.is_ascii_digit()));
                self.insert(text, expression, from_oxc(expression.span()), to);
            }
        }
        Some(())
    }

    /// Appends the value of `expression`, which `whole` stands for in the file.
    fn insert(
        &mut self,
        value: Option<Rc<str>>,
        expression: &Expression<'a>,
        whole: Span,
        to: &mut StaticText,
    ) {
        match value.filter(|value| self.spend(value)) {
            Some(value) => to.text.replace(whole, &value),
            None => to.insert_placeholder(self.source, whole, from_oxc(expression.span())),
        }
    }

    fn spend(&mut self, value: &str) -> bool {
        let left = self.budget_bytes.checked_sub(value.len());
        self.budget_bytes = left.unwrap_or(self.budget_bytes);
        left.is_some()
    }

    /// What `expression` is in a `${}`, when it is known.
    fn value(&mut self, expression: &Expression<'a>, depth: usize) -> Option<Rc<str>> {
        if depth > CONSTANT_CHAIN_MAX {
            return None;
        }
        match expression.get_inner_expression() {
            Expression::StringLiteral(literal) => literal.value.as_str().map(Rc::from),
            Expression::NumericLiteral(number) => {
                let digits = number.raw?.as_str();
                // Other numbers print differently than they are written
                let is_plain = digits.len() <= 15
                    && digits.bytes().all(|byte| byte.is_ascii_digit())
                    && (digits == "0" || !digits.starts_with('0'));
                is_plain.then(|| Rc::from(digits))
            }
            Expression::TemplateLiteral(literal) => self.literal_value(literal, depth),
            Expression::Identifier(identifier) => {
                self.constant_value(identifier.name.as_str(), depth)
            }
            _ => None,
        }
    }

    fn literal_value(&mut self, literal: &TemplateLiteral<'a>, depth: usize) -> Option<Rc<str>> {
        let mut text = SourceText::default();
        let mut expressions = literal.expressions.iter();
        for quasi in &literal.quasis {
            cook(self.source, from_oxc(quasi.span), &mut text)?;
            if let Some(expression) = expressions.next() {
                let value = self.value(expression, depth + 1)?;
                if !self.spend(&value) {
                    return None;
                }
                text.replace(from_oxc(expression.span()), &value);
            }
        }
        Some(Rc::from(text.text))
    }

    fn constant_value(&mut self, name: &str, depth: usize) -> Option<Rc<str>> {
        let constant = self.constants().get_mut(name)?;
        let initializer = match constant {
            Constant::Value(value) => return value.clone(),
            Constant::Initializer(initializer) => *initializer,
        };
        *constant = Constant::Value(None);
        let value = self.value(initializer, depth + 1);
        if let Some(constant) = self.constants().get_mut(name) {
            *constant = Constant::Value(value.clone());
        }
        value
    }

    /// What the constant that `expression` names is declared with.
    pub(crate) fn constant(&mut self, expression: &Expression<'a>) -> Option<&'p Expression<'a>> {
        let Expression::Identifier(identifier) = expression.get_inner_expression() else {
            return None;
        };
        match self.constants().get(identifier.name.as_str())? {
            Constant::Initializer(initializer) => Some(initializer),
            Constant::Value(_) => None,
        }
    }

    fn constants(&mut self) -> &mut HashMap<&'p str, Constant<'p, 'a>> {
        self.constants.get_or_insert_with(|| constants(self.program))
    }
}

impl StaticText {
    /// Appends a placeholder, the same for the same `expression`: `<${tag}></${tag}>` has to
    /// stay balanced. It is a name, which can stand for text, markup and code alike.
    fn insert_placeholder(&mut self, source: &str, whole: Span, expression: Span) {
        let written = expression.slice(source);
        let known = self.unknown.iter().position(|other| other.slice(source) == written);
        let index = known.unwrap_or_else(|| {
            self.unknown.push(expression);
            self.unknown.len() - 1
        });
        let start = offset(self.text.text.len());
        self.text.replace(whole, &format!("oxlint{index}"));
        self.holes.push(Span::new(start, offset(self.text.text.len())));
    }

    /// Where a change of a part of the text is to be made in the file, and the quote of the literal
    /// it is in. `None` when that part is not written as it is in one literal.
    pub(crate) fn editable_span(&self, part: Span) -> Option<(Span, char)> {
        let span = self.text.editable_span(part.start, part.end)?;
        let mut literals = self.literals.iter();
        let (_, quote) =
            literals.find(|(literal, _)| literal.start < span.start && span.end < literal.end)?;
        Some((span, *quote))
    }

    fn is_unknown(&self) -> bool {
        let holes_bytes = self.holes.iter().map(|hole| hole.end - hole.start).sum::<u32>();
        !self.holes.is_empty() && holes_bytes == offset(self.text.text.len())
    }
}

/// The `const` of the file's top level whose name nothing else in the file has: a name bound
/// twice may be another thing where it is read.
fn constants<'p, 'a>(program: &'p Program<'a>) -> HashMap<&'p str, Constant<'p, 'a>> {
    let mut bindings = Bindings::default();
    bindings.visit_program(program);
    let declarations = program.body.iter().filter_map(|statement| match statement {
        Statement::VariableDeclaration(declaration) => Some(&**declaration),
        Statement::ExportDeclaration(export) => match &export.declaration {
            Declaration::VariableDeclaration(declaration) => Some(&**declaration),
            _ => None,
        },
        _ => None,
    });
    declarations
        .filter(|declaration| declaration.kind == VariableDeclarationKind::Const)
        .flat_map(|declaration| &declaration.declarations)
        .filter_map(|declarator| {
            let name = declarator.id.get_binding_identifier()?.name.as_str();
            let is_unique = bindings.counts.get(name) == Some(&1);
            let initializer = declarator.init.as_ref().filter(|_| is_unique)?;
            Some((name, Constant::Initializer(initializer)))
        })
        .collect()
}

#[derive(Debug, Default)]
struct Bindings<'a> {
    counts: HashMap<&'a str, usize>,
}

impl<'a> Visit<'a> for Bindings<'a> {
    fn visit_binding_identifier(&mut self, identifier: &BindingIdentifier<'a>) {
        *self.counts.entry(identifier.name.as_str()).or_default() += 1;
    }
}

/// Appends the characters that `inside`, the raw text of a literal, stands for.
fn cook(source: &str, inside: Span, to: &mut SourceText) -> Option<()> {
    let raw = inside.slice(source);
    let within = |start, end| Span::new(inside.start + offset(start), inside.start + offset(end));
    let mut copied = 0;
    for (at, _) in raw.match_indices('\\') {
        if at < copied {
            continue;
        }
        let (character, length) = escape_sequence(raw.get(at..)?)?;
        to.copy(source, within(copied, at));
        if let Some(character) = character {
            to.replace(within(at, at + length), character.encode_utf8(&mut [0; 4]));
        }
        copied = at + length;
    }
    to.copy(source, within(copied, raw.len()));
    Some(())
}

/// The character of the escape sequence `text` starts with, none for a line continuation, and
/// the length of the sequence.
fn escape_sequence(text: &str) -> Option<(Option<char>, usize)> {
    let escaped = text.get(1..)?.chars().next()?;
    let after = text.get(1 + escaped.len_utf8()..)?;
    let character = match escaped {
        'n' => '\n',
        'r' => '\r',
        't' => '\t',
        'b' => '\x08',
        'f' => '\x0c',
        'v' => '\x0b',
        '\r' if after.starts_with('\n') => return Some((None, 3)),
        '\n' | '\r' | '\u{2028}' | '\u{2029}' => return Some((None, 1 + escaped.len_utf8())),
        '0' if !after.starts_with(|next: char| next.is_ascii_digit()) => '\0',
        '0'..='9' => return None,
        'x' => return Some((Some(char::from_u32(hexadecimal(after.get(..2)?)?)?), 4)),
        'u' => return unicode_character(text),
        _ => escaped,
    };
    Some((Some(character), 1 + escaped.len_utf8()))
}

/// The character of the `\u` escape `text` starts with, which may take two of them.
fn unicode_character(text: &str) -> Option<(Option<char>, usize)> {
    let (code, length) = unicode_escape(text)?;
    if let 0xD800..0xDC00 = code
        && let Some((trail @ 0xDC00..0xE000, trail_length)) =
            text.get(length..).and_then(unicode_escape)
    {
        let code = 0x1_0000 + ((code - 0xD800) << 10) + (trail - 0xDC00);
        return Some((char::from_u32(code), length + trail_length));
    }
    // Half of a surrogate pair is no character
    Some((Some(char::from_u32(code).unwrap_or(char::REPLACEMENT_CHARACTER)), length))
}

/// The code of the `\uXXXX` or `\u{X}` that `text` starts with, and its length.
fn unicode_escape(text: &str) -> Option<(u32, usize)> {
    let digits = text.strip_prefix(r"\u")?;
    if let Some(digits) = digits.strip_prefix('{') {
        let digits = digits.get(..digits.find('}')?)?;
        let code = hexadecimal(digits).filter(|code| *code <= 0x10_FFFF)?;
        return Some((code, digits.len() + 4));
    }
    Some((hexadecimal(digits.get(..4)?)?, 6))
}

fn hexadecimal(digits: &str) -> Option<u32> {
    let is_number = digits.bytes().all(|byte| byte.is_ascii_hexdigit());
    if is_number { u32::from_str_radix(digits, 16).ok() } else { None }
}

#[cfg(test)]
mod tests {
    use oxc_allocator::Allocator;
    use oxc_parser::Parser;
    use oxc_span::SourceType;

    use super::*;

    fn cooked(literal: &str) -> Option<String> {
        let mut text = SourceText::default();
        cook(literal, Span::new(1, offset(literal.len()) - 1), &mut text).map(|()| text.text)
    }

    #[test]
    fn reads_escape_sequences_as_typescript_does() {
        for literal in [
            r#"'it\'s \"é\" \\ \a'"#,
            r"'\n\r\t\b\f\v\0'",
            r"'\x41\u0042\u{43}\u{1F600}\uD83D\uDE00'",
            "'a\\\nb\\\r\nc\\\u{2028}d'",
            r"'\\n\\'",
        ] {
            let allocator = Allocator::default();
            let parsed = Parser::new(&allocator, literal, SourceType::ts()).parse_expression();
            let Ok(Expression::StringLiteral(expected)) = parsed else { panic!("{literal}") };
            assert_eq!(cooked(literal).as_deref(), expected.value.as_str(), "{literal}");
        }
    }

    #[test]
    fn rejects_what_is_no_escape_sequence() {
        for literal in [
            r"'\x4'",
            r"'\u12'",
            r"'\u{110000}'",
            r"'\u{'",
            r"'\1'",
            r"'\01'",
            r"'\u+041'",
            r"'\xé'",
        ] {
            assert_eq!(cooked(literal), None, "{literal}");
        }
        assert_eq!(cooked(r"'\uD83D!'").as_deref(), Some("\u{FFFD}!"));
    }
}
