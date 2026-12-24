use oxc_ast::ast::{BinaryExpression, BinaryOperator, Expression};
use oxc_ast_visit::{Visit, walk};
use oxc_span::GetSpan;
use oxlint_angular_template_syntax::{Code, Span};
use serde_json::Value;

use super::{Options, known_options};
use crate::{Context, Edit, Fix, Remedy, Rule, Suggestion};

/// `==` and `!=`, which convert their operands.
#[derive(Debug)]
pub(crate) struct Eqeqeq {
    allow_null_or_undefined: bool,
}

impl Eqeqeq {
    pub(crate) fn new(options: &Options) -> Result<Self, String> {
        const OPTION: &str = "allowNullOrUndefined";
        known_options(options, &[OPTION])?;
        match options.get(OPTION) {
            None => Ok(Self { allow_null_or_undefined: false }),
            Some(Value::Bool(allow)) => Ok(Self { allow_null_or_undefined: *allow }),
            Some(_) => Err(format!("\"{OPTION}\" must be true or false")),
        }
    }
}

impl Rule for Eqeqeq {
    fn is_local(&self) -> bool {
        true
    }

    fn check_code<'a>(&self, code: &Code<'a>, context: &mut Context<'_, 'a>) {
        Visitor { rule: self, code, context }.visit_expression(code.expression());
    }
}

struct Visitor<'v, 't, 'a> {
    rule: &'v Eqeqeq,
    code: &'v Code<'a>,
    context: &'v mut Context<'t, 'a>,
}

impl<'a> Visit<'a> for Visitor<'_, '_, 'a> {
    fn visit_binary_expression(&mut self, binary: &BinaryExpression<'a>) {
        let operators = match binary.operator {
            BinaryOperator::Equality => Some(("==", "===")),
            BinaryOperator::Inequality => Some(("!=", "!==")),
            _ => None,
        };
        let is_allowed = self.rule.allow_null_or_undefined
            && (is_null_or_undefined(&binary.left) || is_null_or_undefined(&binary.right));
        if let Some((actual, expected)) = operators
            && !is_allowed
        {
            let span = self.code.source_span(binary.span);
            let message = format!("Expected `{expected}` but received `{actual}`");
            let help = "`==` and `!=` convert their operands before they compare them";
            match self.remedy(binary, actual) {
                Some(Remedy::Fix(fix)) => {
                    self.context.report_fix(span, message, help, Some(fix));
                }
                Some(Remedy::Suggestions(suggestions)) => {
                    self.context.report_suggestions(span, message, help, suggestions);
                }
                None => self.context.report(span, message, help),
            }
        }
        walk::walk_binary_expression(self, binary);
    }
}

impl<'a> Visitor<'_, '_, 'a> {
    /// Adds the `=`. A comparison with a string that is not a number gives the same result either
    /// way, unless the other side is not a string: angular-eslint takes it as safe.
    fn remedy(&self, binary: &BinaryExpression<'a>, actual: &str) -> Option<Remedy> {
        let start = self.code.source_span(binary.left.span()).end;
        let between = Span::new(start, self.code.source_span(binary.right.span()).start);
        let at = u32::try_from(self.context.text(between).rfind(actual)? + actual.len()).ok()?;
        let fix = Fix(vec![Edit::new(Span::new(start + at, start + at), "=")]);
        Some(if is_word(&binary.left) || is_word(&binary.right) {
            Remedy::Fix(fix)
        } else {
            let message =
                if actual == "==" { "Replace `==` with `===`" } else { "Replace `!=` with `!==`" };
            Remedy::Suggestions(vec![Suggestion { message, fix }])
        })
    }
}

/// A string literal that does not read as a number.
fn is_word(expression: &Expression<'_>) -> bool {
    let Expression::StringLiteral(literal) = expression else { return false };
    let Some(text) = literal.value.as_str().map(str::trim) else { return false };
    let is_prefixed = ["0x", "0o", "0b"].iter().any(|prefix| {
        let digits = text.get(..2).filter(|it| it.eq_ignore_ascii_case(prefix));
        let radix = match *prefix {
            "0x" => 16,
            "0o" => 8,
            _ => 2,
        };
        digits.is_some()
            && text.get(2..).is_some_and(|rest| u128::from_str_radix(rest, radix).is_ok())
    });
    !is_prefixed && !text.parse::<f64>().is_ok_and(f64::is_finite)
}

fn is_null_or_undefined(expression: &Expression<'_>) -> bool {
    match expression {
        Expression::NullLiteral(_) => true,
        Expression::Identifier(identifier) => identifier.name == "undefined",
        _ => false,
    }
}
