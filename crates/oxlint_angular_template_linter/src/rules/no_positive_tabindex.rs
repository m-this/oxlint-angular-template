use oxc_ast::ast::Expression;
use oxlint_angular_template_syntax::{Code, ast::Element};

use super::bindings::{Role, bindings, is_dom_element};
use crate::{Context, Rule};

/// `tabindex="1"`, which goes before everything else in the tab order.
#[derive(Debug)]
pub(crate) struct NoPositiveTabindex;

impl Rule for NoPositiveTabindex {
    fn is_local(&self) -> bool {
        true
    }

    fn check_element<'a>(&self, element: &Element<'a>, context: &mut Context<'_, 'a>) {
        for binding in bindings(element, context) {
            let Some(value) = binding.attribute.value else { continue };
            let is_positive = match binding.role {
                Role::Text => is_positive(context.text(value.span)),
                Role::Output => false,
                _ => {
                    is_dom_element(element)
                        && context
                            .template
                            .attribute_code(binding.attribute)
                            .is_some_and(is_positive_literal)
                }
            };
            if binding.name == "tabindex" && is_positive {
                context.report(
                    value.span,
                    "The `tabindex` attribute should not be positive",
                    "Write `0` to follow the order of the page, or `-1` to leave it",
                );
            }
        }
    }
}

fn is_positive(value: &str) -> bool {
    value.trim().parse::<f64>().is_ok_and(|number| number > 0.0)
}

fn is_positive_literal(code: &Code<'_>) -> bool {
    match code.expression() {
        _ if !code.pipelines.is_empty() => false,
        Expression::NumericLiteral(literal) => literal.value > 0.0,
        Expression::StringLiteral(literal) => literal.value.as_str().is_some_and(is_positive),
        _ => false,
    }
}

#[cfg(test)]
#[path = "no_positive_tabindex_tests.rs"]
mod tests;
