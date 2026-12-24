use oxc_ast::ast::{BinaryOperator, Expression};
use oxlint_angular_template_syntax::{
    Code,
    ast::{Element, Namespace},
};

use super::bindings::{Binding, Role, bindings};
use crate::{Context, Rule};

/// `<img src>`, which `ngSrc` loads when it is needed and at the right size.
#[derive(Debug)]
pub(crate) struct PreferNgsrc;

impl Rule for PreferNgsrc {
    fn is_local(&self) -> bool {
        true
    }

    fn check_element<'a>(&self, element: &Element<'a>, context: &mut Context<'_, 'a>) {
        if element.key != "img" || element.namespace != Namespace::Html {
            return;
        }
        let bindings = bindings(element, context);
        let find = |name| {
            let named = bindings.iter().filter(|it| it.role.has_value() && it.name == name);
            // The inputs first
            named.min_by_key(|binding| binding.role == Role::Text)
        };
        let Some(source) = find("src") else { return };
        if find("ngSrc").is_some() {
            context.report(
                source.attribute.span(),
                "Only [ngSrc] should exist on an img element. Delete the [src] attribute.",
                "`ngSrc` sets `src` itself",
            );
        } else if !is_data_url(source, context) {
            context.report(
                source.attribute.span(),
                "The attribute [ngSrc] should be used for img elements instead of [src].",
                "Import `NgOptimizedImage` in the component to use it",
            );
        }
    }
}

/// `ngSrc` refuses `data:` URLs.
fn is_data_url(source: &Binding<'_, '_>, context: &Context<'_, '_>) -> bool {
    let Some(value) = source.attribute.value else { return false };
    let text = context.text(value.span);
    if source.role == Role::Text {
        return text.trim().starts_with("data:");
    }
    !text.contains("{{")
        && context.template.attribute_code(source.attribute).is_some_and(starts_with_data)
}

fn starts_with_data(code: &Code<'_>) -> bool {
    if !code.pipelines.is_empty() {
        return false;
    }
    let first = match code.expression() {
        Expression::BinaryExpression(sum) if sum.operator == BinaryOperator::Addition => &sum.left,
        expression => expression,
    };
    matches!(first, Expression::StringLiteral(literal)
        if literal.value.as_str().is_some_and(|text| text.trim().starts_with("data:")))
}

#[cfg(test)]
#[path = "prefer_ngsrc_tests.rs"]
mod tests;
