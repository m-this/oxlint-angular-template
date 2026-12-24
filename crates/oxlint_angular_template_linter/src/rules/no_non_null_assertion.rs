use oxc_ast::ast::TSNonNullExpression;
use oxc_ast_visit::{Visit, walk};
use oxlint_angular_template_syntax::Code;

use crate::{Context, Rule};

/// `a!`, which hides a `null` from the type checks.
#[derive(Debug)]
pub(crate) struct NoNonNullAssertion;

impl Rule for NoNonNullAssertion {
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
    fn visit_ts_non_null_expression(&mut self, assertion: &TSNonNullExpression<'a>) {
        self.context.report(
            self.code.source_span(assertion.span),
            "Avoid using the non-null assertion operator (!) in templates. This bypasses type safety and can lead to runtime errors.",
            "Write `?.`, or test the value with `@if`",
        );
        walk::walk_ts_non_null_expression(self, assertion);
    }
}

#[cfg(test)]
#[path = "no_non_null_assertion_tests.rs"]
mod tests;
