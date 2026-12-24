//! The attributes of an element as Angular's compiler sorts them: plain, inputs and outputs.

use oxlint_angular_template_syntax::{
    Span,
    ast::{AngularAttribute, Attribute, AttributeKind, Element, Namespace},
};

use crate::Context;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Role {
    /// `title="a"`.
    Text,
    /// `[title]="a"` and `title="{{ a }}"`.
    Property,
    /// `[attr.title]="a"`.
    Attribute,
    /// `[class.a]="b"`.
    Class,
    /// `[style.width.px]="a"`.
    Style,
    /// `[@fade]="a"`.
    Animation,
    /// `[(value)]="a"`, an input and an output.
    TwoWay,
    /// `(click)="a()"`.
    Output,
}

impl Role {
    pub(super) fn is_input(self) -> bool {
        !matches!(self, Self::Text | Self::Output)
    }

    /// An input or a plain attribute.
    pub(super) fn has_value(self) -> bool {
        self != Self::Output
    }
}

pub(super) struct Binding<'e, 'a> {
    pub(super) attribute: &'e Attribute<'a>,
    pub(super) role: Role,
    /// What the attribute binds, as written: `attr.title` of `[attr.title]`.
    pub(super) target: Span,
    /// The name in Angular's syntax tree: `title` of `[attr.title]`, `width` of `[style.width.px]`.
    pub(super) name: &'a str,
}

/// The bindings of an element, without its references, its `let-` variables, its `i18n` markers and
/// its structural directive.
pub(super) fn bindings<'e, 'a>(
    element: &'e Element<'a>,
    context: &Context<'_, 'a>,
) -> Vec<Binding<'e, 'a>> {
    element.attributes.iter().filter_map(|attribute| binding(attribute, context)).collect()
}

fn binding<'e, 'a>(
    attribute: &'e Attribute<'a>,
    context: &Context<'_, 'a>,
) -> Option<Binding<'e, 'a>> {
    let (role, target) = match &attribute.kind {
        AttributeKind::Plain => {
            let name = context.text(attribute.name);
            if name.starts_with('@') {
                let target = Span::new(attribute.name.start + 1, attribute.name.end);
                (Role::Animation, target)
            } else if name.starts_with('#') || name.starts_with("ref-") || name.starts_with("let-")
            {
                return None;
            } else {
                (Role::Text, attribute.name)
            }
        }
        AttributeKind::Angular(kind) => {
            let role = match kind {
                AngularAttribute::Property(..) | AngularAttribute::Interpolation(_) => {
                    Role::Property
                }
                AngularAttribute::TwoWay(..) => Role::TwoWay,
                AngularAttribute::Event(..) => Role::Output,
                AngularAttribute::Template(_) | AngularAttribute::I18n => return None,
            };
            (role, kind.target(attribute.name))
        }
        _ => return None,
    };
    let text = context.text(target);
    let (role, name) = if role == Role::Property { property(text) } else { (role, text) };
    Some(Binding { attribute, role, target, name })
}

fn property(target: &str) -> (Role, &str) {
    if let Some(name) = target.strip_prefix("attr.") {
        (Role::Attribute, name)
    } else if let Some(name) = target.strip_prefix("class.") {
        (Role::Class, name)
    } else if let Some(name) = target.strip_prefix("style.") {
        (Role::Style, name.split_once('.').map_or(name, |(name, _unit)| name))
    } else if let Some(name) = target.strip_prefix('@') {
        (Role::Animation, name)
    } else {
        (Role::Property, target)
    }
}

/// Whether it is in the page: `<ng-template>` and `<ng-content>` are not.
pub(super) fn is_rendered(element: &Element<'_>) -> bool {
    !matches!(element.key, "ng-template" | "ng-content")
}

/// The name in Angular's syntax tree: `:svg:rect` for the `<rect>` of an `<svg>`.
pub(super) fn element_name(element: &Element<'_>, context: &Context<'_, '_>) -> String {
    let written = context.text(element.name);
    let local = written.rsplit(':').next().unwrap_or(written);
    match element.namespace {
        Namespace::Html => written.to_owned(),
        Namespace::Svg => format!(":svg:{local}"),
        Namespace::MathMl => format!(":math:{local}"),
    }
}

/// Whether the browser knows the element, by the names angular-eslint takes from `aria-query`.
pub(super) fn is_dom_element(element: &Element<'_>) -> bool {
    match element.namespace {
        Namespace::Html => DOM_ELEMENTS.binary_search(&element.key).is_ok(),
        Namespace::Svg => element.key == "svg",
        Namespace::MathMl => element.key == "math",
    }
}

/// Sorted.
#[rustfmt::skip]
const DOM_ELEMENTS: [&str; 133] = [
    "a", "abbr", "acronym", "address", "applet", "area", "article", "aside", "audio", "b", "base",
    "bdi", "bdo", "big", "blink", "blockquote", "body", "br", "button", "canvas", "caption",
    "center", "cite", "code", "col", "colgroup", "content", "data", "datalist", "dd", "del",
    "details", "dfn", "dialog", "dir", "div", "dl", "dt", "em", "embed", "fieldset", "figcaption",
    "figure", "font", "footer", "form", "frame", "frameset", "h1", "h2", "h3", "h4", "h5", "h6",
    "head", "header", "hgroup", "hr", "html", "i", "iframe", "img", "input", "ins", "kbd",
    "keygen", "label", "legend", "li", "link", "main", "map", "mark", "marquee", "menu",
    "menuitem", "meta", "meter", "nav", "noembed", "noscript", "object", "ol", "optgroup",
    "option", "output", "p", "param", "picture", "pre", "progress", "q", "rb", "rp", "rt", "rtc",
    "ruby", "s", "samp", "script", "section", "select", "selectedcontent", "slot", "small",
    "source", "spacer", "span", "strike", "strong", "style", "sub", "summary", "sup", "table",
    "tbody", "td", "template", "textarea", "tfoot", "th", "thead", "time", "title", "tr", "track",
    "tt", "u", "ul", "var", "video", "wbr", "xmp",
];

/// Where the values of the `(x)` bindings are, in order.
pub(super) fn output_values(context: &Context<'_, '_>) -> Vec<Span> {
    let attributes = context.template.elements().flat_map(|element| &element.attributes);
    let outputs = attributes.filter(|attribute| {
        matches!(attribute.kind, AttributeKind::Angular(AngularAttribute::Event(..)))
    });
    outputs.filter_map(|attribute| Some(attribute.value?.span)).collect()
}

/// Whether one of `spans`, which are in order and apart, holds `span`.
pub(super) fn is_in_any(spans: &[Span], span: Span) -> bool {
    let after = spans.partition_point(|it| it.start <= span.start);
    after.checked_sub(1).and_then(|at| spans.get(at)).is_some_and(|it| span.end <= it.end)
}
