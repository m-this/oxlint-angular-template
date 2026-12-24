use oxc_ast::ast::Expression;
use oxlint_angular_template_syntax::{
    ExpressionKind, Template,
    ast::{AngularAttribute, AngularValueInterpolation, Attribute, AttributeKind, Element},
};

use super::{Refusals, is_empty};

pub(super) fn check(template: &Template<'_>, element: &Element<'_>, refusals: &mut Refusals) {
    let mut has_structural_directive = false;
    let mut references = Vec::new();
    for attribute in &element.attributes {
        let name = attribute.name.slice(template.source);
        let span = attribute.span();
        match &attribute.kind {
            AttributeKind::Plain => {
                if let Some(variable) = name.strip_prefix("let-") {
                    if element.key == "ng-template" {
                        check_name(variable, "variable", attribute, refusals);
                    } else {
                        refusals.add(span, "\"let-\" is only supported on ng-template elements.");
                    }
                } else if let Some(reference) =
                    name.strip_prefix('#').or_else(|| name.strip_prefix("ref-"))
                {
                    check_name(reference, "reference", attribute, refusals);
                    if !reference.is_empty() && references.contains(&reference) {
                        let message =
                            format!("Reference \"#{reference}\" is defined more than once");
                        refusals.add(span, message);
                    }
                    references.push(reference);
                }
            }
            AttributeKind::Angular(kind) => {
                if matches!(kind, AngularAttribute::Template(_)) {
                    if has_structural_directive {
                        refusals.add(
                            span,
                            "Can't have multiple template bindings on one element. Use only one attribute prefixed with *",
                        );
                    }
                    has_structural_directive = true;
                }
                let target = kind.target(attribute.name).slice(template.source);
                check_binding(template, attribute, kind, refusals);
                if element.key == "ng-container"
                    && !matches!(kind, AngularAttribute::Event(..) | AngularAttribute::Template(_))
                    && target.starts_with("attr.")
                {
                    refusals.add(
                        span,
                        "Attribute bindings are not supported on ng-container. Use property bindings instead.",
                    );
                }
            }
            _ => {}
        }
    }
}

fn check_name(name: &str, kind: &str, attribute: &Attribute<'_>, refusals: &mut Refusals) {
    if name.contains('-') {
        refusals.add(attribute.span(), format!("\"-\" is not allowed in {kind} names"));
    } else if name.is_empty() {
        let kind = if kind == "variable" { "Variable" } else { "Reference" };
        refusals.add(attribute.span(), format!("{kind} does not have a name"));
    }
}

fn check_binding(
    template: &Template<'_>,
    attribute: &Attribute<'_>,
    kind: &AngularAttribute<'_>,
    refusals: &mut Refusals,
) {
    let is_two_way = matches!(kind, AngularAttribute::TwoWay(..));
    if !check_value(template, attribute, kind, refusals)
        || !(is_two_way || matches!(kind, AngularAttribute::Event(..)))
    {
        return;
    }
    let value = attribute.value.map_or("", |value| value.span.slice(template.source));
    let is_empty = match kind {
        AngularAttribute::Event(Some(action), _) => action.statements.is_empty(),
        _ => is_empty(value),
    };
    if is_empty {
        refusals.add(attribute.span(), "Empty expressions are not allowed");
    } else if is_two_way
        && let Some(code) = template.attribute_code(attribute)
        && code.pipelines.is_empty()
        && !is_assignable(code.expression())
    {
        refusals.add(attribute.span(), "Unsupported expression in a two-way binding");
    }
}

/// Checks the code of an attribute, and tells whether nothing is wrong in it.
fn check_value(
    template: &Template<'_>,
    attribute: &Attribute<'_>,
    kind: &AngularAttribute<'_>,
    refusals: &mut Refusals,
) -> bool {
    let kinds: &[ExpressionKind] = match kind {
        AngularAttribute::Property(..) => &[ExpressionKind::Binding],
        AngularAttribute::TwoWay(..) => &[ExpressionKind::Binding, ExpressionKind::Action],
        AngularAttribute::Event(..) => &[ExpressionKind::Action],
        AngularAttribute::Template(_) => &[ExpressionKind::TemplateBindings],
        AngularAttribute::Interpolation(interpolations) => {
            return check_interpolations(template, interpolations, refusals);
        }
        AngularAttribute::I18n => &[],
    };
    attribute.value.is_none_or(|value| {
        kinds.iter().all(|kind| refusals.check_code(template, value.span, *kind))
    })
}

pub(super) fn check_interpolations(
    template: &Template<'_>,
    interpolations: &[AngularValueInterpolation<'_>],
    refusals: &mut Refusals,
) -> bool {
    interpolations.iter().fold(true, |is_right, interpolation| {
        let expression = interpolation.expression;
        refusals.check_code(template, expression, ExpressionKind::Interpolation) && is_right
    })
}

/// Whether a two-way binding can write to `expression`.
fn is_assignable(expression: &Expression<'_>) -> bool {
    match expression {
        Expression::Identifier(identifier) => identifier.name != "undefined",
        Expression::StaticMemberExpression(_) | Expression::ComputedMemberExpression(_) => true,
        Expression::TSNonNullExpression(non_null) => is_assignable(&non_null.expression),
        Expression::CallExpression(call) => {
            matches!(&call.callee, Expression::Identifier(callee) if callee.name == "$any")
                && matches!(
                    call.arguments.as_slice(),
                    [argument] if argument.as_expression().is_some_and(is_assignable)
                )
        }
        _ => false,
    }
}
