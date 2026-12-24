use oxc_ast::ast::{BinaryExpression, BinaryOperator, Expression};
use oxc_ast_visit::{Visit, walk};
use oxlint_angular_template_syntax::Code;
use serde_json::Value;

use super::{Options, known_options};
use crate::{Context, Rule};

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
            self.context.report(
                self.code.source_span(binary.span),
                format!("Expected `{expected}` but received `{actual}`"),
                "`==` and `!=` convert their operands before they compare them",
            );
        }
        walk::walk_binary_expression(self, binary);
    }
}

fn is_null_or_undefined(expression: &Expression<'_>) -> bool {
    match expression {
        Expression::NullLiteral(_) => true,
        Expression::Identifier(identifier) => identifier.name == "undefined",
        _ => false,
    }
}
