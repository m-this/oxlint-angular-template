//! What the accessibility rules read on an element, as angular-eslint reads it on Angular's tree.

use oxc_ast::ast::{Expression, ObjectPropertyKind};
use oxlint_angular_template_syntax::{
    Template,
    ast::{AngularAttribute, Attribute, AttributeKind, Element, Namespace, NodeId, NodeKind},
};

use super::aria_tables::{
    DOM_ELEMENTS, INTERACTIVE_ROLE_SCHEMAS, NON_INTERACTIVE_ROLE_SCHEMAS, NON_INTERACTIVE_ROLES,
    Schema, WIDGET_SCHEMAS,
};
use crate::Context;

/// Elements Angular knows that aria-query does not list.
const OTHER_DOM_ELEMENTS: [&str; 6] = ["slot", "rb", "template", "selectedcontent", "svg", "math"];
const PRESENTATION_ROLES: [&str; 2] = ["none", "presentation"];

/// The elements of a template with their nodes, without `<ng-template>` and `<ng-content>`, which
/// Angular does not count as elements.
pub(super) fn elements<'t, 'a>(
    template: &'t Template<'a>,
) -> impl Iterator<Item = (NodeId, &'t Element<'a>)> {
    let nodes = template.root.nodes.iter().enumerate();
    nodes.filter_map(|(index, node)| Some((NodeId::from_index(index), element(&node.kind)?)))
}

pub(super) fn element<'t, 'a>(kind: &'t NodeKind<'a>) -> Option<&'t Element<'a>> {
    match kind {
        NodeKind::Element(element) if is_counted(element) => Some(element),
        _ => None,
    }
}

/// Angular does not count `<ng-template>` and `<ng-content>` as elements.
pub(super) fn is_counted(element: &Element<'_>) -> bool {
    !matches!(element.key, "ng-template" | "ng-content")
}

/// For each node, whether it or an element around it matches. In one pass: parents come first.
pub(super) fn within<'a>(
    template: &Template<'a>,
    mut matches: impl FnMut(&Element<'a>) -> bool,
) -> Vec<bool> {
    let mut found: Vec<bool> = Vec::with_capacity(template.root.nodes.len());
    for node in &template.root.nodes {
        let around = node.parent.and_then(|parent| found.get(parent.index()));
        let around = around.copied().unwrap_or(false);
        found.push(around || element(&node.kind).is_some_and(&mut matches));
    }
    found
}

pub(super) fn is_marked(marks: &[bool], id: NodeId) -> bool {
    marks.get(id.index()).copied().unwrap_or(false)
}

/// The tag name, unless it is inside an `<svg>` or a `<math>`, where Angular prefixes it with the
/// namespace and no rule knows it.
pub(super) fn dom_name<'a>(element: &Element<'a>, context: &Context<'_, 'a>) -> Option<&'a str> {
    let name = context.text(element.name);
    let is_foreign_content =
        element.namespace != Namespace::Html && !matches!(element.key, "svg" | "math");
    (!is_foreign_content).then_some(name)
}

pub(super) fn is_dom_element(name: &str) -> bool {
    DOM_ELEMENTS.contains(&name) || OTHER_DOM_ELEMENTS.contains(&name)
}

/// Whether the element is in the DOM, whatever the case of its tag.
pub(super) fn is_dom<'a>(element: &Element<'a>, context: &Context<'_, 'a>) -> bool {
    dom_name(element, context).is_some_and(|name| is_dom_element(&name.to_ascii_lowercase()))
}

/// An attribute or an input of an element.
pub(super) struct Binding<'e, 'a> {
    pub(super) attribute: &'e Attribute<'a>,
    /// Angular's name: `x` for `x`, `[x]`, `[attr.x]`, `[class.x]` and `[style.x.px]`.
    pub(super) name: &'a str,
    /// The name as bound, without `attr.`: `class.x` for `[class.x]`.
    pub(super) full_name: &'a str,
    pub(super) is_input: bool,
    /// Bound through `attr.`.
    pub(super) is_attr: bool,
}

/// The attributes of an element, then its inputs, as Angular lists them.
pub(super) fn bindings<'e, 'a>(
    element: &'e Element<'a>,
    context: &Context<'_, 'a>,
) -> Vec<Binding<'e, 'a>> {
    let mut bindings = element
        .attributes
        .iter()
        .filter_map(|attribute| binding(attribute, context))
        .collect::<Vec<_>>();
    bindings.sort_by_key(|binding| binding.is_input);
    bindings
}

fn binding<'e, 'a>(
    attribute: &'e Attribute<'a>,
    context: &Context<'_, 'a>,
) -> Option<Binding<'e, 'a>> {
    let (target, is_input) = match &attribute.kind {
        AttributeKind::Plain => {
            let name = context.text(attribute.name);
            if name.starts_with('#') || name.starts_with("ref-") {
                return None;
            }
            (name, name.starts_with('@'))
        }
        AttributeKind::Angular(
            kind @ (AngularAttribute::Property(..)
            | AngularAttribute::TwoWay(..)
            | AngularAttribute::Interpolation(_)),
        ) => (context.text(kind.target(attribute.name)), true),
        _ => return None,
    };
    let full_name = target.strip_prefix("attr.");
    let is_attr = is_input && full_name.is_some();
    let full_name = full_name.unwrap_or(target);
    let name = if is_attr {
        full_name
    } else if let Some(class) = target.strip_prefix("class.") {
        class
    } else if let Some(style) = target.strip_prefix("style.") {
        style.split('.').next().unwrap_or(style)
    } else {
        target.strip_prefix('@').unwrap_or(target)
    };
    Some(Binding { attribute, name, full_name, is_input, is_attr })
}

/// What the template alone tells about a value.
#[derive(Debug, PartialEq)]
pub(super) enum Value<'a> {
    /// A plain attribute's value or a string literal.
    Text(&'a str),
    Boolean(bool),
    Number(f64),
    Null,
    Undefined,
    Array,
    /// The keys of an object literal, with their values when they are strings.
    Object(Vec<(String, Option<&'a str>)>),
    /// Anything only the running application knows.
    Dynamic,
}

impl Value<'_> {
    /// Whether JavaScript's `String(value)` is `true`.
    pub(super) fn is_true(&self) -> bool {
        matches!(self, Value::Boolean(true) | Value::Text("true"))
    }
}

pub(super) fn value<'a>(binding: &Binding<'_, 'a>, context: &Context<'_, 'a>) -> Value<'a> {
    let attribute = binding.attribute;
    match &attribute.kind {
        AttributeKind::Plain => {
            Value::Text(attribute.value.map_or("", |value| context.text(value.span)))
        }
        AttributeKind::Angular(AngularAttribute::Property(..) | AngularAttribute::TwoWay(..)) => {
            context
                .template
                .attribute_code(attribute)
                .filter(|code| code.pipelines.is_empty())
                .map_or(Value::Dynamic, |code| literal(code.expression()))
        }
        _ => Value::Dynamic,
    }
}

fn literal<'a>(expression: &Expression<'a>) -> Value<'a> {
    match expression {
        Expression::StringLiteral(literal) => {
            literal.value.as_str().map_or(Value::Dynamic, Value::Text)
        }
        Expression::BooleanLiteral(literal) => Value::Boolean(literal.value),
        Expression::NumericLiteral(literal) => Value::Number(literal.value),
        Expression::NullLiteral(_) => Value::Null,
        Expression::Identifier(identifier) if identifier.name == "undefined" => Value::Undefined,
        Expression::ArrayExpression(_) => Value::Array,
        Expression::ObjectExpression(object) => {
            let properties = object.properties.iter().filter_map(|property| {
                let ObjectPropertyKind::ObjectProperty(property) = property else { return None };
                let value = match &property.value {
                    Expression::StringLiteral(literal) => literal.value.as_str(),
                    _ => None,
                };
                Some((property.key.static_name()?.into_cow_str()?.into_owned(), value))
            });
            Value::Object(properties.collect())
        }
        _ => Value::Dynamic,
    }
}

/// The value of the first attribute or input bound as `full_name`.
pub(super) fn value_of<'a>(
    bindings: &[Binding<'_, 'a>],
    full_name: &str,
    context: &Context<'_, 'a>,
) -> Option<Value<'a>> {
    let binding = bindings.iter().find(|binding| binding.full_name == full_name)?;
    Some(value(binding, context))
}

/// The events an element listens to, `[(x)]` listening to `xChange`.
pub(super) fn outputs<'a>(element: &Element<'a>, context: &Context<'_, 'a>) -> Vec<String> {
    let outputs = element.attributes.iter().filter_map(|attribute| match &attribute.kind {
        AttributeKind::Angular(kind @ AngularAttribute::Event(..)) => {
            Some(context.text(kind.target(attribute.name)).to_owned())
        }
        AttributeKind::Angular(kind @ AngularAttribute::TwoWay(..)) => {
            Some(format!("{}Change", context.text(kind.target(attribute.name))))
        }
        _ => None,
    });
    outputs.collect()
}

pub(super) fn has_presentation_role<'a>(element: &Element<'a>, context: &Context<'_, 'a>) -> bool {
    matches!(
        value_of(&bindings(element, context), "role", context),
        Some(Value::Text(role)) if PRESENTATION_ROLES.contains(&role)
    )
}

/// For each node, whether it is out of the accessibility tree.
pub(super) fn hidden_from_screen_reader(context: &Context<'_, '_>) -> Vec<bool> {
    within(context.template, |element| is_hidden(element, context))
}

fn is_hidden<'a>(element: &Element<'a>, context: &Context<'_, 'a>) -> bool {
    let bindings = bindings(element, context);
    let value = |name: &str| value_of(&bindings, name, context);
    if let Some(Value::Text(style)) = value("style") {
        let style = style
            .chars()
            .filter(|character| !character.is_whitespace() && !matches!(character, '\'' | '"'))
            .collect::<String>();
        if style.contains("display:none") || style.contains("visibility:hidden") {
            return true;
        }
    }
    let hides = |(key, value): &(String, Option<&str>)| {
        matches!((key.as_str(), value), ("display", Some("none")) | ("visibility", Some("hidden")))
    };
    matches!(value("ngStyle"), Some(Value::Object(styles)) if styles.iter().any(hides))
        || value("style.display") == Some(Value::Text("none"))
        || value("style.visibility") == Some(Value::Text("hidden"))
        || value("style.display.none").is_some_and(|value| value.is_true())
        || value("style.visibility.hidden").is_some_and(|value| value.is_true())
        || ["aria-hidden", "hidden"].into_iter().any(|name| {
            value(name).is_some_and(|value| value.is_true() || value == Value::Text(""))
        })
        || (element.key == "input"
            && matches!(value("type"), Some(Value::Text(kind)) if kind.eq_ignore_ascii_case("hidden")))
}

pub(super) fn is_disabled<'a>(element: &Element<'a>, context: &Context<'_, 'a>) -> bool {
    let bindings = bindings(element, context);
    let value = |name: &str| value_of(&bindings, name, context);
    value("disabled").is_some_and(|value| value != Value::Undefined)
        || matches!(value("aria-disabled"), Some(Value::Text(it)) if it.eq_ignore_ascii_case("true"))
        || value("aria-disabled") == Some(Value::Boolean(true))
}

pub(super) fn is_content_editable<'a>(element: &Element<'a>, context: &Context<'_, 'a>) -> bool {
    match value_of(&bindings(element, context), "contenteditable", context) {
        Some(Value::Text(it)) => it.is_empty() || it.eq_ignore_ascii_case("true"),
        Some(Value::Boolean(it)) => it,
        _ => false,
    }
}

/// Whether the DOM makes the element interactive by itself, as a `<button>` is.
pub(super) fn is_interactive<'a>(element: &Element<'a>, context: &Context<'_, 'a>) -> bool {
    if !is_dom(element, context) {
        return false;
    }
    let tag = context.text(element.name);
    let bindings = bindings(element, context);
    let matches = |schema: &Schema| {
        tag.eq_ignore_ascii_case(schema.name)
            && schema.attributes.iter().all(|&(name, expected)| {
                bindings.iter().any(|binding| {
                    // A router link gives an anchor its `href`
                    (tag == "a" && binding.name == "routerLink")
                        || (binding.name == name
                            && expected.is_none_or(|expected| {
                                expected.is_empty()
                                    || value_of(&bindings, name, context)
                                        == Some(Value::Text(expected))
                            }))
                })
            })
    };
    INTERACTIVE_ROLE_SCHEMAS.iter().any(matches)
        || (!NON_INTERACTIVE_ROLE_SCHEMAS.iter().any(matches) && WIDGET_SCHEMAS.iter().any(matches))
}

pub(super) fn has_non_interactive_role<'a>(
    element: &Element<'a>,
    context: &Context<'_, 'a>,
) -> bool {
    matches!(
        value_of(&bindings(element, context), "role", context),
        Some(Value::Text(role)) if NON_INTERACTIVE_ROLES.contains(&role)
    )
}

#[cfg(test)]
mod tests {
    use crate::rules::tests::{invalid, only};

    const RULES: [&str; 11] = [
        "alt-text",
        "click-events-have-key-events",
        "elements-content",
        "interactive-supports-focus",
        "label-has-associated-control",
        "mouse-events-have-key-events",
        "no-autofocus",
        "no-distracting-elements",
        "role-has-required-aria",
        "table-scope",
        "valid-aria",
    ];

    /// Deep enough for a rule that walks the tree from each element to never end.
    #[test]
    fn stays_linear_and_calm_on_hostile_templates() {
        const DEPTH: usize = 20_000;
        let open = r#"<label><a (click)="a()" (mouseover)="b()" autofocus>"#;
        let nested = format!("{}{}", open.repeat(DEPTH), "</a></label>".repeat(DEPTH));
        let broken = r#"<div role="{{" (click)="(" [aria-level]="a +" [ngStyle]="{" *x="(">"#;
        for rule in RULES {
            let linter = crate::Linter::new(crate::Config::from_json(&only(rule, "")).unwrap());
            let _ = linter.lint_template(&nested);
            let _ = linter.lint_template(broken);
        }
    }

    #[test]
    fn counts_blank_text_as_content_but_not_a_comment() {
        let config = only("elements-content", "");
        crate::rules::tests::assert_valid(&config, &["<a> </a>", "<a>\n</a>"]);
        insta::assert_snapshot!(invalid(&config, &["<a><!-- icon --></a>"]));
    }

    /// angular-eslint means to skip it, but compares the syntax nodes of the object with strings.
    #[test]
    fn hides_what_ng_style_hides() {
        let config = only("click-events-have-key-events", "");
        crate::rules::tests::assert_valid(
            &config,
            &[r#"<div [ngStyle]="{ display: 'none' }" (click)="a()"></div>"#],
        );
    }
}
