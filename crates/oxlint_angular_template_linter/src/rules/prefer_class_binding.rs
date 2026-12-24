use oxc_ast::ast::{Expression, ObjectPropertyKind, PropertyKey};
use oxlint_angular_template_syntax::ast::Element;

use super::bindings::bindings;
use crate::{Context, Rule};

/// `[ngClass]`, where `[class]` does the same without a directive.
#[derive(Debug)]
pub(crate) struct PreferClassBinding;

impl Rule for PreferClassBinding {
    fn is_local(&self) -> bool {
        true
    }

    fn check_element<'a>(&self, element: &Element<'a>, context: &mut Context<'_, 'a>) {
        for binding in bindings(element, context) {
            if !binding.role.is_input() || binding.name != "ngClass" {
                continue;
            }
            let value = binding.attribute.value.map_or("", |value| context.text(value.span));
            let code = context.template.attribute_code(binding.attribute);
            // What cannot be read may need `ngClass`
            let needs_directive = match code {
                Some(code) => {
                    code.pipelines.iter().all(|it| it.operand != code.span)
                        && has_key_of_two_classes(code.expression())
                }
                None => !value.trim().is_empty(),
            };
            if !needs_directive {
                context.report(
                    binding.attribute.span(),
                    "Consider using [class] bindings instead of [ngClass] where applicable.",
                    "Keep `[ngClass]` for an object that is changed in place",
                );
            }
        }
    }
}

/// `{ 'a b': c }`, which `[class]` does not take.
fn has_key_of_two_classes(expression: &Expression<'_>) -> bool {
    let Expression::ObjectExpression(object) = expression else { return false };
    object.properties.iter().any(|property| match property {
        ObjectPropertyKind::ObjectProperty(property) => match &property.key {
            PropertyKey::StaticStringLiteral(key) => {
                key.value.as_str().is_some_and(|key| key.split_whitespace().count() > 1)
            }
            _ => false,
        },
        _ => false,
    })
}

#[cfg(test)]
#[path = "prefer_class_binding_tests.rs"]
mod tests;
