use std::collections::BTreeMap;

use oxlint_angular_template_syntax::{
    Span,
    ast::{AngularAttribute, Attribute, AttributeKind, Content, Element, Node, NodeId, NodeKind},
};
use regex::Regex;

use super::{
    Options,
    bindings::{Role, bindings, element_name},
    flag, known_options, names, pattern,
    translations::translated_nodes,
};
use crate::{Context, Rule};

/// Attributes nobody translates.
#[rustfmt::skip]
const ALLOWED_ATTRIBUTES: [&str; 34] = [
    "autocomplete", "charset", "class", "color", "colspan", "dir", "fill", "for", "formArrayName",
    "formControlName", "formGroupName", "height", "href", "id", "lang", "list", "name", "ngClass",
    "ngProjectAs", "role", "routerLink", "routerLinkActive", "src", "stroke", "stroke-width",
    "style", "svgIcon", "tabindex", "target", "type", "value", "viewBox", "width", "xmlns",
];

/// Text without `i18n`, and `i18n` without what the translators need.
#[derive(Debug)]
#[expect(clippy::struct_excessive_bools, reason = "the options of angular-eslint")]
pub(crate) struct I18n {
    allows_markup: bool,
    checks_attributes: bool,
    checks_duplicate_ids: bool,
    checks_ids: bool,
    checks_text: bool,
    requires_description: bool,
    requires_meaning: bool,
    allowed_bound_text: Option<Regex>,
    ignored_attributes: Vec<String>,
    ignored_tags: Vec<String>,
}

impl I18n {
    pub(crate) fn new(options: &Options) -> Result<Self, String> {
        known_options(
            options,
            &[
                "allowMarkupInContent",
                "boundTextAllowedPattern",
                "checkAttributes",
                "checkDuplicateId",
                "checkId",
                "checkText",
                "ignoreAttributes",
                "ignoreTags",
                "requireDescription",
                "requireMeaning",
            ],
        )?;
        Ok(Self {
            allows_markup: flag(options, "allowMarkupInContent", true)?,
            checks_attributes: flag(options, "checkAttributes", true)?,
            checks_duplicate_ids: flag(options, "checkDuplicateId", true)?,
            checks_ids: flag(options, "checkId", true)?,
            checks_text: flag(options, "checkText", true)?,
            requires_description: flag(options, "requireDescription", false)?,
            requires_meaning: flag(options, "requireMeaning", false)?,
            allowed_bound_text: pattern(options, "boundTextAllowedPattern")?,
            ignored_attributes: names(options, "ignoreAttributes")?,
            ignored_tags: names(options, "ignoreTags")?,
        })
    }

    fn ignores_attribute(&self, element: &str, name: &str, value: &str) -> bool {
        let is_ignored = |name: &str| self.ignored_attributes.iter().any(|it| it == name);
        ALLOWED_ATTRIBUTES.contains(&name)
            || is_ignored(name)
            || is_ignored(&format!("{element}[{name}]"))
            || matches!(value, "true" | "false")
            || starts_with_number(value)
    }
}

const MISSING_ID_HELP: &str = "Write it after `@@`: `i18n=\"meaning|description@@id\"`";
const MISSING_DESCRIPTION: &str = "Missing i18n description on element. See more at https://angular.dev/guide/i18n-common-prepare#i18n-metadata-for-translation";
const MISSING_DESCRIPTION_HELP: &str = "Write it before the ID: `i18n=\"description@@id\"`";

/// Where each custom ID is.
type CustomIds = BTreeMap<String, Vec<Span>>;

impl Rule for I18n {
    fn check_template(&self, context: &mut Context<'_, '_>) {
        let template = context.template;
        let translated = translated_nodes(template);
        let is_translated =
            |id: Option<NodeId>| id.is_some_and(|id| translated.get(id.index()) == Some(&true));
        let mut custom_ids = CustomIds::new();
        // Whether to leave the text in each node alone. Nodes come after their parent
        let mut leaves_text = Vec::<bool>::with_capacity(translated.len());
        let mut leaves_all = Vec::<bool>::with_capacity(translated.len());
        for (index, node) in template.root.nodes.iter().enumerate() {
            let id = NodeId::from_index(index);
            let of_parent = |states: &Vec<bool>| {
                node.parent.and_then(|parent| states.get(parent.index())).copied().unwrap_or(false)
            };
            let mut leaves_text_in = of_parent(&leaves_text);
            // Angular translates an ICU as a whole, and drops scripts and styles
            let leaves_all_in = of_parent(&leaves_all)
                || matches!(node.kind, NodeKind::AngularIcu(_))
                || matches!(&node.kind, NodeKind::Element(element) if element.content == Content::Raw);
            if let NodeKind::Element(element) = &node.kind
                && !leaves_all_in
                && element.key != "ng-content"
            {
                let name = element_name(element, context);
                let is_ignored = self.ignored_tags.contains(&name);
                leaves_text_in = is_ignored;
                if !is_ignored {
                    if is_translated(node.parent) {
                        if !self.allows_markup {
                            context.report(
                                element.start_tag,
                                "Avoid HTML markup in an element with an i18n attribute.",
                                "The translators would have to copy the markup",
                            );
                        }
                    } else if is_translated(Some(id)) || !self.allows_markup {
                        self.check_marked_element(element, &mut custom_ids, context);
                    }
                    if element.key != "ng-template" {
                        self.check_attributes(element, &name, &mut custom_ids, context);
                    }
                }
            }
            if self.checks_text && !leaves_all_in && !leaves_text_in && !is_translated(Some(id)) {
                self.check_texts(id, context);
            }
            leaves_text.push(leaves_text_in);
            leaves_all.push(leaves_all_in);
        }
        if self.checks_duplicate_ids {
            report_duplicates(&custom_ids, context);
        }
    }
}

impl I18n {
    fn check_marked_element<'a>(
        &self,
        element: &Element<'a>,
        custom_ids: &mut CustomIds,
        context: &mut Context<'_, 'a>,
    ) {
        let value = marker(element, "", context).map(|marker| marker.value);
        let metadata =
            Metadata::parse(value.flatten().map_or("", |value| context.text(value.span)));
        if self.checks_ids {
            if metadata.custom_id.is_empty() {
                context.report(
                    element.start_tag,
                    "Missing custom ID on element. See more at https://angular.dev/guide/i18n-optional-manage-marked-text",
                    MISSING_ID_HELP,
                );
            } else {
                let spans = custom_ids.entry(metadata.custom_id.to_owned()).or_default();
                spans.push(element.start_tag);
            }
        }
        if value.is_none() {
            return;
        }
        if self.requires_description && metadata.description.is_empty() {
            context.report(element.start_tag, MISSING_DESCRIPTION, MISSING_DESCRIPTION_HELP);
        }
        if self.requires_meaning && metadata.meaning.is_empty() {
            context.report(
                element.start_tag,
                "Missing i18n meaning on element. See more at https://angular.dev/guide/i18n-common-prepare#i18n-metadata-for-translation",
                "Write it before the description: `i18n=\"meaning|description@@id\"`",
            );
        }
    }

    fn check_attributes<'a>(
        &self,
        element: &Element<'a>,
        element_name: &str,
        custom_ids: &mut CustomIds,
        context: &mut Context<'_, 'a>,
    ) {
        for binding in bindings(element, context) {
            let Some(value) = binding.attribute.value else { continue };
            let value = context.text(value.span);
            if binding.role != Role::Text || !has_letter(value) {
                continue;
            }
            let name = binding.name;
            let Some(marker) = marker(element, name, context) else {
                if self.checks_attributes && !self.ignores_attribute(element_name, name, value) {
                    context.report(
                        binding.attribute.name,
                        format!("Attribute \"{name}\" has no corresponding i18n attribute. See more at https://angular.dev/guide/i18n-common-prepare#mark-element-attributes-for-translations"),
                        "Add `i18n-` and the name of the attribute, or put it in `ignoreAttributes`",
                    );
                }
                continue;
            };
            let metadata =
                Metadata::parse(marker.value.map_or("", |value| context.text(value.span)));
            if self.checks_ids {
                if metadata.custom_id.is_empty() {
                    context.report(
                        binding.attribute.name,
                        format!("Missing custom ID on attribute \"i18n-{name}\". See more at https://angular.dev/guide/i18n-optional-manage-marked-text"),
                        MISSING_ID_HELP,
                    );
                } else {
                    let spans = custom_ids.entry(metadata.custom_id.to_owned()).or_default();
                    spans.push(binding.attribute.span());
                }
            }
            if self.requires_description && metadata.description.is_empty() {
                context.report(
                    binding.attribute.name,
                    MISSING_DESCRIPTION,
                    MISSING_DESCRIPTION_HELP,
                );
            }
        }
    }

    /// Checks the texts right under a node. Angular reads `a {{ b }} c` as one.
    fn check_texts(&self, parent: NodeId, context: &mut Context<'_, '_>) {
        let children = context.template.root.children(parent).map(|(_, node)| node);
        let children = children.collect::<Vec<_>>();
        let are_one_text = |a: &&Node<'_>, b: &&Node<'_>| is_text(a) && is_text(b);
        for nodes in children.chunk_by(are_one_text) {
            let (Some(first), Some(last)) = (nodes.first(), nodes.last()) else { continue };
            let is_untranslated = match &first.kind {
                NodeKind::AngularIcu(_) => true,
                NodeKind::Text(_) | NodeKind::Interpolation(_) => {
                    let is_plain = |node: &&&Node<'_>| matches!(node.kind, NodeKind::Text(_));
                    let plain = nodes.iter().filter(is_plain);
                    let text = plain.map(|node| context.text(node.span)).collect::<String>();
                    let is_bound = !nodes.iter().all(|node| is_plain(&node));
                    let allowed = self.allowed_bound_text.as_ref().filter(|_| is_bound);
                    has_letter(&text) && !allowed.is_some_and(|it| it.is_match(text.trim()))
                }
                _ => false,
            };
            if is_untranslated {
                let start = match &first.kind {
                    NodeKind::Text(text) if !text.is_whitespace_only() => text.content.start,
                    NodeKind::Text(_) => first.span.end,
                    _ => first.span.start,
                };
                context.report(
                    Span::new(start, last.span.end),
                    "Each element containing text node should have an i18n attribute. See more at https://angular.dev/guide/i18n-common-prepare#icu-expressions and https://angular.dev/guide/i18n-common-prepare#mark-text-in-component-template",
                    "Add `i18n` to the element, or wrap the text in `<ng-container i18n>`",
                );
            }
        }
    }
}

/// The marker that translates `name`, or the content of the element when `name` is empty.
fn marker<'e, 'a>(
    element: &'e Element<'a>,
    name: &str,
    context: &Context<'_, 'a>,
) -> Option<&'e Attribute<'a>> {
    element.attributes.iter().find(|attribute| {
        matches!(&attribute.kind, AttributeKind::Angular(kind @ AngularAttribute::I18n)
            if context.text(kind.target(attribute.name)) == name)
    })
}

fn is_text(node: &Node<'_>) -> bool {
    matches!(node.kind, NodeKind::Text(_) | NodeKind::Interpolation(_))
}

fn report_duplicates(custom_ids: &CustomIds, context: &mut Context<'_, '_>) {
    for (custom_id, spans) in custom_ids.iter().filter(|(_, spans)| spans.len() > 1) {
        for span in spans {
            context.report(
                *span,
                format!("Duplicate custom ID \"@@{custom_id}\". See more at https://angular.dev/guide/i18n-optional-manage-marked-text#define-unique-custom-ids"),
                "Angular gives the translation of the first one to all of them",
            );
        }
    }
}

/// The value of an `i18n` attribute: `meaning|description@@id`.
struct Metadata<'s> {
    meaning: &'s str,
    description: &'s str,
    custom_id: &'s str,
}

impl<'s> Metadata<'s> {
    fn parse(value: &'s str) -> Self {
        let value = value.trim();
        let (text, custom_id) = value.split_once("@@").unwrap_or((value, ""));
        let (meaning, description) = text.split_once('|').unwrap_or(("", text));
        Self { meaning, description, custom_id }
    }
}

/// Whether there is something to translate. The name of a character reference is not:
/// `&nbsp;` is no text, but `&eacute;` is.
fn has_letter(text: &str) -> bool {
    let mut pieces = text.split('&');
    let first = pieces.next().unwrap_or_default();
    first.contains(char::is_alphabetic)
        || pieces.any(|piece| match piece.split_once(';') {
            Some((name, rest)) if is_reference_name(name) => {
                is_letter_reference(name) || rest.contains(char::is_alphabetic)
            }
            _ => piece.contains(char::is_alphabetic),
        })
}

fn is_reference_name(name: &str) -> bool {
    let name = name.strip_prefix('#').unwrap_or(name);
    !name.is_empty() && name.bytes().all(|byte| byte.is_ascii_alphanumeric())
}

/// By the names HTML gives to letters: `eacute`, `ccedil`, `oelig`.
fn is_letter_reference(name: &str) -> bool {
    const LETTER_SUFFIXES: [&str; 12] = [
        "acute", "grave", "circ", "uml", "tilde", "cedil", "ring", "slash", "lig", "caron",
        "breve", "ogon",
    ];
    if let Some(number) = name.strip_prefix('#') {
        let code = match number.strip_prefix(['x', 'X']) {
            Some(digits) => u32::from_str_radix(digits, 16),
            None => number.parse(),
        };
        return code.ok().and_then(char::from_u32).is_some_and(char::is_alphabetic);
    }
    // `acute` alone is the accent
    LETTER_SUFFIXES.iter().any(|suffix| name.strip_suffix(suffix).is_some_and(|it| !it.is_empty()))
}

/// As `parseFloat` reads it: `12px` starts with a number.
fn starts_with_number(text: &str) -> bool {
    let text = text.trim_start();
    let unsigned = text.strip_prefix(['+', '-']).unwrap_or(text);
    unsigned.strip_prefix('.').unwrap_or(unsigned).starts_with(|it: char| it.is_ascii_digit())
}

#[cfg(test)]
#[path = "i18n_tests.rs"]
mod tests;
