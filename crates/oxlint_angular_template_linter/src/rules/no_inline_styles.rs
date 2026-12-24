use oxc_ast::ast::{ArrayExpressionElement, Expression, ObjectPropertyKind, UnaryOperator};
use oxlint_angular_template_syntax::{
    Code,
    ast::{AngularAttribute, Attribute, AttributeKind, Element},
};
use serde_json::Value;

use super::{
    Options,
    bindings::{Role, bindings, element_name, is_rendered},
    known_options,
};
use crate::{Context, Rule};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Allowed {
    Never,
    /// When the value is not known from the template alone.
    Dynamic,
    Always,
}

impl Allowed {
    fn new(options: &Options, option: &str) -> Result<Self, String> {
        match options.get(option) {
            None | Some(Value::Bool(false)) => Ok(Self::Never),
            Some(Value::Bool(true)) => Ok(Self::Always),
            Some(Value::String(text)) if text == "dynamic" => Ok(Self::Dynamic),
            Some(_) => Err(format!("\"{option}\" must be true, false or \"dynamic\"")),
        }
    }
}

/// `style="…"`, `[style.x]` and `[ngStyle]`, for what a class can do.
#[derive(Debug)]
pub(crate) struct NoInlineStyles {
    ng_style: Allowed,
    bind_to_style: Allowed,
}

impl NoInlineStyles {
    pub(crate) fn new(options: &Options) -> Result<Self, String> {
        const NG_STYLE: &str = "allowNgStyle";
        const BIND_TO_STYLE: &str = "allowBindToStyle";
        known_options(options, &[NG_STYLE, BIND_TO_STYLE])?;
        Ok(Self {
            ng_style: Allowed::new(options, NG_STYLE)?,
            bind_to_style: Allowed::new(options, BIND_TO_STYLE)?,
        })
    }
}

impl Rule for NoInlineStyles {
    fn is_local(&self) -> bool {
        true
    }

    fn check_element<'a>(&self, element: &Element<'a>, context: &mut Context<'_, 'a>) {
        if !is_rendered(element) {
            return;
        }
        let has_inline_style = bindings(element, context).iter().any(|binding| {
            let allowed = match (binding.role, binding.name) {
                (Role::Text | Role::Attribute, "style") => Allowed::Never,
                (Role::Style, _) | (Role::Property, "style") => self.bind_to_style,
                (Role::Property, "ngStyle") => self.ng_style,
                _ => return false,
            };
            match allowed {
                Allowed::Never => true,
                Allowed::Dynamic => is_constant_value(binding.attribute, context),
                Allowed::Always => false,
            }
        });
        if has_inline_style {
            let name = element_name(element, context);
            context.report(
                element.start_tag,
                format!("<{name}/> element should not have inline styles via style attribute. Please use classes instead."),
                "Write a class in the style sheet of the component",
            );
        }
    }
}

fn is_constant_value(attribute: &Attribute<'_>, context: &Context<'_, '_>) -> bool {
    let template = context.template;
    if let AttributeKind::Angular(AngularAttribute::Interpolation(interpolations)) = &attribute.kind
    {
        return interpolations.iter().all(|interpolation| {
            context.text(interpolation.expression).trim().is_empty()
                || template.first_code(interpolation.expression).is_some_and(is_constant_code)
        });
    }
    let Some(value) = attribute.value else { return true };
    context.text(value.span).trim().is_empty()
        || template.first_code(value.span).is_some_and(is_constant_code)
}

fn is_constant_code(code: &Code<'_>) -> bool {
    code.pipelines.is_empty() && is_constant(code.expression())
}

/// Made of literals only.
fn is_constant(expression: &Expression<'_>) -> bool {
    match expression {
        Expression::StringLiteral(_)
        | Expression::NumericLiteral(_)
        | Expression::BooleanLiteral(_)
        | Expression::NullLiteral(_) => true,
        Expression::Identifier(identifier) => identifier.name == "undefined",
        Expression::ObjectExpression(object) => {
            object.properties.iter().all(|property| match property {
                ObjectPropertyKind::ObjectProperty(property) => is_constant(&property.value),
                ObjectPropertyKind::SpreadProperty(spread) => is_constant(&spread.argument),
                ObjectPropertyKind::MethodProperty(_) => false,
            })
        }
        Expression::ArrayExpression(array) => array.elements.iter().all(|element| match element {
            ArrayExpressionElement::Elision(_) => true,
            ArrayExpressionElement::SpreadElement(_) => false,
            element => element.as_expression().is_some_and(is_constant),
        }),
        Expression::TemplateLiteral(template) => template.expressions.iter().all(is_constant),
        Expression::ParenthesizedExpression(parentheses) => is_constant(&parentheses.expression),
        Expression::BinaryExpression(binary) => {
            is_constant(&binary.left) && is_constant(&binary.right)
        }
        Expression::LogicalExpression(logical) => {
            is_constant(&logical.left) && is_constant(&logical.right)
        }
        Expression::ConditionalExpression(conditional) => {
            is_constant(&conditional.test)
                && is_constant(&conditional.consequent)
                && is_constant(&conditional.alternate)
        }
        Expression::UnaryExpression(unary) => {
            unary.operator != UnaryOperator::Delete && is_constant(&unary.argument)
        }
        Expression::TSNonNullExpression(assertion) => is_constant(&assertion.expression),
        _ => false,
    }
}

#[cfg(test)]
#[path = "no_inline_styles_tests.rs"]
mod tests;
