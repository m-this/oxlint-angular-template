use std::cmp::Ordering;

use oxlint_angular_template_syntax::{
    Span,
    ast::{AngularAttribute, AngularBindingForm, Attribute, AttributeKind, Element, NodeKind},
};
use regex::Regex;
use serde_json::Value;

use super::{Options, flag, known_options, names, pattern, text, translations::translated_nodes};
use crate::{Context, Rule};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    StructuralDirective,
    TemplateReference,
    Attribute,
    Input,
    TwoWay,
    Output,
}

/// In the default order.
const KINDS: [(Kind, &str); 6] = [
    (Kind::StructuralDirective, "STRUCTURAL_DIRECTIVE"),
    (Kind::TemplateReference, "TEMPLATE_REFERENCE"),
    (Kind::Attribute, "ATTRIBUTE_BINDING"),
    (Kind::Input, "INPUT_BINDING"),
    (Kind::TwoWay, "TWO_WAY_BINDING"),
    (Kind::Output, "OUTPUT_BINDING"),
];

#[derive(Debug)]
struct CustomGroup {
    name: String,
    pattern: Regex,
}

/// The attributes of an element, in the order of their groups.
#[derive(Debug)]
pub(crate) struct AttributesOrder {
    is_alphabetical: bool,
    /// Names of kinds and of custom groups, each once.
    order: Vec<String>,
    custom_groups: Vec<CustomGroup>,
}

impl AttributesOrder {
    pub(crate) fn new(options: &Options) -> Result<Self, String> {
        known_options(options, &["alphabetical", "order", "customGroups"])?;
        let custom_groups = custom_groups(options)?;
        let order = if options.contains_key("order") {
            names(options, "order")?
        } else {
            KINDS.map(|(_, name)| name.to_owned()).to_vec()
        };
        let kinds = KINDS.iter().map(|(_, name)| *name);
        let groups = kinds.chain(custom_groups.iter().map(|group| group.name.as_str()));
        let groups = groups.collect::<Vec<_>>();
        for (index, group) in groups.iter().enumerate() {
            if groups.iter().take(index).any(|other| other == group) {
                return Err(format!(
                    "\"customGroups\" has \"{group}\" twice, or it is a built-in group"
                ));
            }
            if order.iter().filter(|name| name == group).count() != 1 {
                return Err(format!("\"order\" must have \"{group}\" once"));
            }
        }
        if let Some(name) = order.iter().find(|name| !groups.contains(&name.as_str())) {
            return Err(format!("\"order\" has \"{name}\", which is not a group"));
        }
        Ok(Self { is_alphabetical: flag(options, "alphabetical", false)?, order, custom_groups })
    }

    /// The place of the group of an attribute.
    fn rank(&self, item: &Item<'_>) -> usize {
        let name = item.sort_name();
        let custom = self.custom_groups.iter().find(|group| group.pattern.is_match(name));
        let kind = KINDS.iter().find(|(kind, _)| *kind == item.kind).map(|(_, name)| *name);
        let group = custom.map(|group| group.name.as_str()).or(kind);
        self.order.iter().position(|name| Some(name.as_str()) == group).unwrap_or_default()
    }

    fn compare(
        &self,
        (a_rank, a): (usize, &Item<'_>),
        (b_rank, b): (usize, &Item<'_>),
    ) -> Ordering {
        let ranks = a_rank.cmp(&b_rank);
        if !self.is_alphabetical {
            return ranks;
        }
        // The `i18n-` marker stays next to its attribute
        let same_name_rank = |item: &Item<'_>| match item.kind {
            _ if item.is_marker => 2,
            Kind::Attribute | Kind::Input => 1,
            _ => 0,
        };
        ranks
            .then_with(|| a.sort_name().cmp(b.sort_name()))
            .then_with(|| same_name_rank(a).cmp(&same_name_rank(b)))
    }
}

fn custom_groups(options: &Options) -> Result<Vec<CustomGroup>, String> {
    let invalid = || "\"customGroups\" must be an array of objects".to_owned();
    let Some(groups) = options.get("customGroups") else { return Ok(Vec::new()) };
    let groups = groups.as_array().ok_or_else(invalid)?.iter().map(|group| {
        let Value::Object(group) = group else { return Err(invalid()) };
        known_options(group, &["groupName", "attributeNamePattern"])?;
        let missing =
            || "a custom group needs \"groupName\" and \"attributeNamePattern\"".to_owned();
        Ok(CustomGroup {
            name: text(group, "groupName")?.ok_or_else(missing)?,
            pattern: pattern(group, "attributeNamePattern")?.ok_or_else(missing)?,
        })
    });
    groups.collect()
}

struct Item<'a> {
    kind: Kind,
    name: &'a str,
    /// `i18n-title`.
    is_marker: bool,
    span: Span,
}

impl<'a> Item<'a> {
    /// A marker goes with its attribute.
    fn sort_name(&self) -> &'a str {
        if self.is_marker {
            self.name.strip_prefix("i18n-").unwrap_or(self.name)
        } else {
            self.name
        }
    }

    fn message_name(&self) -> String {
        let name = self.name;
        match self.kind {
            Kind::StructuralDirective => format!("`*{name}`"),
            Kind::TemplateReference => format!("`#{name}`"),
            Kind::Input if !self.is_marker => format!("`[{name}]`"),
            Kind::TwoWay => format!("`[({name})]`"),
            Kind::Output => format!("`({name})`"),
            Kind::Attribute | Kind::Input => format!("`{name}`"),
        }
    }
}

impl Rule for AttributesOrder {
    fn check_template(&self, context: &mut Context<'_, '_>) {
        let translated = translated_nodes(context.template);
        for (node, is_translated) in context.template.root.nodes.iter().zip(translated) {
            if let NodeKind::Element(element) = &node.kind
                && element.key != "ng-content"
            {
                self.check(element, is_translated, context);
            }
        }
    }
}

impl AttributesOrder {
    fn check(&self, element: &Element<'_>, is_translated: bool, context: &mut Context<'_, '_>) {
        let has_markers = is_translated
            || element
                .attributes
                .iter()
                .any(|attribute| context.text(attribute.name).starts_with("i18n-"));
        let items = if has_markers {
            written_items(element, context)
        } else {
            let attributes = element.attributes.iter();
            attributes.flat_map(|attribute| items(element, attribute, context)).collect()
        };
        let mut sorted = items.iter().map(|item| (self.rank(item), item)).collect::<Vec<_>>();
        sorted.sort_by(|a, b| self.compare(*a, *b));
        let differs = |(actual, (_, expected)): (&Item<'_>, &(usize, &Item<'_>))| {
            !std::ptr::eq(actual, *expected)
        };
        let mut pairs = items.iter().zip(&sorted);
        let (Some(first), Some(last)) = (pairs.clone().position(differs), pairs.rposition(differs))
        else {
            return;
        };
        let moved = items.get(first..=last).unwrap_or_default();
        let expected = sorted.iter().map(|(_, item)| *item).skip(first).take(moved.len());
        let (Some(start), Some(end)) = (moved.first(), moved.last()) else { return };
        context.report(
            Span::new(start.span.start, end.span.end),
            format!(
                "The element's attributes/bindings did not match the expected order: expected {} instead of {}",
                message_names(expected),
                message_names(moved.iter()),
            ),
            "The `order` option sets the order of the groups",
        );
    }
}

fn message_names<'i, 'a: 'i>(items: impl Iterator<Item = &'i Item<'a>>) -> String {
    items.map(Item::message_name).collect::<Vec<_>>().join(", ")
}

/// What Angular's compiler makes of an attribute. It does not keep `i18n`.
fn items<'a>(
    element: &Element<'a>,
    attribute: &Attribute<'a>,
    context: &Context<'_, 'a>,
) -> Vec<Item<'a>> {
    let span = attribute.span();
    let item = |kind, name| Item { kind, name, is_marker: false, span };
    let name = context.text(attribute.name);
    let kind = match &attribute.kind {
        AttributeKind::Plain => {
            let reference = name.strip_prefix('#').or_else(|| name.strip_prefix("ref-"));
            return vec![match reference {
                Some(reference) => item(Kind::TemplateReference, reference),
                None => item(Kind::Attribute, name),
            }];
        }
        AttributeKind::Angular(kind) => kind,
        _ => return Vec::new(),
    };
    let target = context.text(kind.target(attribute.name));
    match kind {
        AngularAttribute::Property(_, AngularBindingForm::Delimited) => {
            vec![item(Kind::Input, target)]
        }
        AngularAttribute::Property(..) | AngularAttribute::Interpolation(_) => {
            vec![item(Kind::Attribute, target)]
        }
        AngularAttribute::TwoWay(_, AngularBindingForm::Delimited) => {
            vec![item(Kind::TwoWay, target)]
        }
        // angular-eslint takes `bindon-a` for two attributes
        AngularAttribute::TwoWay(..) => {
            vec![item(Kind::Attribute, target), item(Kind::Output, target)]
        }
        AngularAttribute::Event(..) => vec![item(Kind::Output, target)],
        // On `<ng-template>`, it belongs to another template around it
        AngularAttribute::Template(_) if element.key == "ng-template" => Vec::new(),
        AngularAttribute::Template(_) => vec![item(Kind::StructuralDirective, target)],
        AngularAttribute::I18n => Vec::new(),
    }
}

/// The attributes as written, which angular-eslint reads when some are `i18n` markers.
fn written_items<'a>(element: &Element<'a>, context: &Context<'_, 'a>) -> Vec<Item<'a>> {
    let attributes = element
        .attributes
        .iter()
        .filter(|attribute| !matches!(attribute.kind, AttributeKind::StartTagComment(_)));
    let mut items = attributes
        .map(|attribute| {
            let written = context.text(attribute.name);
            let (kind, name) = written_kind(written);
            let is_marker = kind == Kind::Attribute && written.starts_with("i18n-");
            Item { kind, name, is_marker, span: attribute.span() }
        })
        .collect::<Vec<_>>();
    // A marker is in the group of its attribute
    let annotated = items
        .iter()
        .filter(|item| {
            !item.is_marker && matches!(item.kind, Kind::Attribute | Kind::Input | Kind::TwoWay)
        })
        .map(|item| (item.name, item.kind))
        .collect::<Vec<_>>();
    for marker in items.iter_mut().filter(|item| item.is_marker) {
        let name = marker.sort_name();
        if let Some((_, kind)) = annotated.iter().find(|(annotated, _)| *annotated == name) {
            marker.kind = *kind;
        }
    }
    items
}

fn written_kind(name: &str) -> (Kind, &str) {
    let between = |open: &str, close: &str| name.strip_prefix(open)?.strip_suffix(close);
    if let Some(name) = name.strip_prefix('#') {
        (Kind::TemplateReference, name)
    } else if let Some(name) = name.strip_prefix('*') {
        (Kind::StructuralDirective, name)
    } else if let Some(name) = between("[(", ")]") {
        (Kind::TwoWay, name)
    } else if let Some(name) = between("[", "]") {
        (Kind::Input, name)
    } else if let Some(name) = between("(", ")") {
        (Kind::Output, name)
    } else {
        (Kind::Attribute, name)
    }
}

#[cfg(test)]
#[path = "attributes_order_tests.rs"]
mod tests;
