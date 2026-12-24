use oxc_ast::ast::{CallExpression, Expression};
use oxc_ast_visit::{Visit, walk};
use oxlint_angular_template_syntax::Code;

use crate::{Context, Rule};

/// `$any(a)`, which turns the type checks of a template off.
#[derive(Debug)]
pub(crate) struct NoAny;

impl Rule for NoAny {
    fn is_local(&self) -> bool {
        true
    }

    fn check_code<'a>(&self, code: &Code<'a>, context: &mut Context<'_, 'a>) {
        Visitor { code, context }.visit_expression(code.expression());
    }
}

struct Visitor<'v, 't, 'a> {
    code: &'v Code<'a>,
    context: &'v mut Context<'t, 'a>,
}

impl<'a> Visit<'a> for Visitor<'_, '_, 'a> {
    fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
        if !call.optional && is_any(&call.callee) {
            self.context.report(
                self.code.source_span(call.span),
                "Avoid using \"$any\" in templates",
                "Give the property of the component the type the template needs",
            );
        }
        walk::walk_call_expression(self, call);
    }
}

/// `$any` or `this.$any`.
fn is_any(callee: &Expression<'_>) -> bool {
    match callee {
        Expression::Identifier(identifier) => identifier.name == "$any",
        Expression::StaticMemberExpression(member) => {
            member.property.name == "$any"
                && !member.optional
                && matches!(member.object, Expression::ThisExpression(_))
        }
        _ => false,
    }
}

#[cfg(test)]
#[path = "no_any_tests.rs"]
mod tests;
