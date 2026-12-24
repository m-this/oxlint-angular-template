use oxc_ast::ast::{Expression, LogicalOperator, ObjectPropertyKind, PropertyKey};
use oxc_span::GetSpan;
use oxlint_angular_template_syntax::{Code, ast::Element};

use super::bindings::{Role, bindings, is_rendered};
use crate::{Context, Rule};

/// `[class]="{ 'a b': c }"`, where a key is one class, not two.
#[derive(Debug)]
pub(crate) struct NoMultiTokenClassKey;

impl Rule for NoMultiTokenClassKey {
    fn is_local(&self) -> bool {
        true
    }

    fn check_element<'a>(&self, element: &Element<'a>, context: &mut Context<'_, 'a>) {
        if !is_rendered(element) || element.key == "ng-container" {
            return;
        }
        for binding in bindings(element, context) {
            if matches!(binding.role, Role::Property | Role::TwoWay)
                && binding.name == "class"
                && !context.text(binding.attribute.name).eq("class")
                && let Some(code) = context.template.attribute_code(binding.attribute)
            {
                check_classes(code.expression(), code, context);
            }
        }
    }
}

/// Checks the keys of the objects `expression` may give.
fn check_classes<'a>(expression: &Expression<'a>, code: &Code<'a>, context: &mut Context<'_, 'a>) {
    let span = code.source_span(expression.span());
    if code.pipelines.iter().any(|pipeline| pipeline.operand == span) {
        return;
    }
    match expression {
        Expression::ParenthesizedExpression(parentheses) => {
            check_classes(&parentheses.expression, code, context);
        }
        Expression::TSNonNullExpression(assertion) => {
            check_classes(&assertion.expression, code, context);
        }
        Expression::ConditionalExpression(conditional) => {
            check_classes(&conditional.consequent, code, context);
            check_classes(&conditional.alternate, code, context);
        }
        Expression::LogicalExpression(logical) => {
            if logical.operator != LogicalOperator::And {
                check_classes(&logical.left, code, context);
            }
            check_classes(&logical.right, code, context);
        }
        Expression::ObjectExpression(object) => {
            for property in &object.properties {
                match property {
                    ObjectPropertyKind::ObjectProperty(property) => {
                        check_key(&property.key, code, context);
                    }
                    ObjectPropertyKind::SpreadProperty(spread) => {
                        check_classes(&spread.argument, code, context);
                    }
                    ObjectPropertyKind::MethodProperty(_) => {}
                }
            }
        }
        _ => {}
    }
}

fn check_key(key: &PropertyKey<'_>, code: &Code<'_>, context: &mut Context<'_, '_>) {
    let PropertyKey::StaticStringLiteral(literal) = key else { return };
    let Some(classes) = literal.value.as_str() else { return };
    let message = if classes.contains(' ') {
        // Angular drops a key made of spaces too, but there is no class to lose
        if classes.trim_matches([' ', '\t', '\n', '\x0c', '\r']).is_empty() {
            return;
        }
        "Object keys in a `[class]` binding are single class names. Angular silently drops a key that contains a space, so none of its classes are applied."
    } else if classes.contains(['\t', '\n', '\x0c', '\r']) {
        "Object keys in a `[class]` binding are single class names. A key that contains a tab or newline is passed to `classList.add`, which throws an `InvalidCharacterError` at runtime."
    } else {
        return;
    };
    context.report(
        code.source_span(literal.span),
        message,
        "Write one key per class, each with the same condition",
    );
}

#[cfg(test)]
#[path = "no_multi_token_class_key_tests.rs"]
mod tests;
