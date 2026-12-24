use oxc_ast::ast::{BinaryExpression, BinaryOperator, Expression};
use oxc_ast_visit::{Visit, walk};
use oxc_span::GetSpan;
use oxlint_angular_template_syntax::Code;

use crate::{Context, Rule};

/// `'a' + b` for a template literal.
#[derive(Debug)]
pub(crate) struct PreferTemplateLiteral;

impl Rule for PreferTemplateLiteral {
    fn is_local(&self) -> bool {
        true
    }

    fn check_code<'a>(&self, code: &Code<'a>, context: &mut Context<'_, 'a>) {
        // A component mostly has its template in backticks, which another one would have to escape
        if context.file_name.is_some() {
            Visitor { code, context }.visit_expression(code.expression());
        }
    }
}

struct Visitor<'v, 't, 'a> {
    code: &'v Code<'a>,
    context: &'v mut Context<'t, 'a>,
}

impl<'a> Visitor<'_, '_, 'a> {
    /// Visits the operands of an addition, but not the additions right under it: `a`, `b` and `c` of
    /// `a + b + c`.
    fn visit_operands(&mut self, addition: &BinaryExpression<'a>) {
        for operand in [&addition.left, &addition.right] {
            match operand {
                Expression::BinaryExpression(inner) if is_addition(inner) => {
                    self.visit_operands(inner);
                }
                operand => self.visit_expression(operand),
            }
        }
    }

    fn has_string(&self, addition: &BinaryExpression<'a>) -> bool {
        self.is_or_adds_string(&addition.left) || self.is_or_adds_string(&addition.right)
    }

    fn is_or_adds_string(&self, expression: &Expression<'a>) -> bool {
        let inner = match expression {
            Expression::ParenthesizedExpression(parentheses) => &parentheses.expression,
            expression => expression,
        };
        match inner {
            _ if self.is_piped(inner) => false,
            Expression::StringLiteral(_) | Expression::TemplateLiteral(_) => true,
            Expression::BinaryExpression(binary) if is_addition(binary) => self.has_string(binary),
            _ => false,
        }
    }

    fn is_piped(&self, expression: &Expression<'a>) -> bool {
        let span = self.code.source_span(expression.span());
        self.code.pipelines.iter().any(|pipeline| pipeline.operand == span)
    }
}

impl<'a> Visit<'a> for Visitor<'_, '_, 'a> {
    fn visit_binary_expression(&mut self, binary: &BinaryExpression<'a>) {
        if !is_addition(binary) {
            walk::walk_binary_expression(self, binary);
            return;
        }
        if self.has_string(binary) {
            self.context.report(
                self.code.source_span(binary.span),
                "Prefer using template literal instead of concatenating strings or expressions",
                "Write one string in backticks, with `${}` around each expression",
            );
        }
        self.visit_operands(binary);
    }
}

fn is_addition(binary: &BinaryExpression<'_>) -> bool {
    binary.operator == BinaryOperator::Addition
}

#[cfg(test)]
#[path = "prefer_template_literal_tests.rs"]
mod tests;
