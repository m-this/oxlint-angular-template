//! The rules for the names of inputs and outputs.

use std::collections::BTreeSet;

use regex::Regex;

use super::{
    super::{
        Options, known_options, names,
        selector::{Language, Selector},
        syntax_tree::{Tree, TreeId},
    },
    classes::{
        COMPONENT_OR_DIRECTIVE, INPUT, OUTPUT, TEXT, alias, metadata_names, metadata_property,
        output_aliases,
    },
    native_events::NATIVE_EVENTS,
};
use crate::{Fix, Remedy, Rule, TypeScriptContext};
use oxlint_angular_template_syntax::Span;

/// `no-inputs-metadata-property` and `no-outputs-metadata-property`.
#[derive(Debug)]
pub(crate) struct NoMetadataProperty {
    property: Selector,
    message: &'static str,
}

impl NoMetadataProperty {
    pub(crate) fn new(property: &str, message: &'static str) -> Result<Self, String> {
        let property = format!("{COMPONENT_OR_DIRECTIVE} {}", metadata_property(property));
        Ok(Self { property: Selector::parse(&property, Language::TypeScript)?, message })
    }
}

impl Rule for NoMetadataProperty {
    fn check_typescript(&self, context: &mut TypeScriptContext<'_>) {
        let tree = context.tree();
        for property in tree.select(&self.property) {
            if !tree.is_in_host_directives(tree.ancestor(property, 3)) {
                context.report(tree.span(property), self.message);
            }
        }
    }
}

/// Every name an output has: its property, its alias, or both in `outputs`.
fn output_names() -> Result<Selector, String> {
    let (in_metadata, aliases) = (metadata_names("outputs"), output_aliases());
    let names = format!(
        "{in_metadata}, {aliases}, \
         :matches(PropertyDefinition, MethodDefinition[kind='get'])[computed=false]:has({OUTPUT}) \
         > :matches(Identifier, Literal), \
         PropertyDefinition[computed=false]:has(CallExpression[callee.name='output']) \
         > :matches(Identifier, Literal)"
    );
    Selector::parse(&names, Language::TypeScript)
}

/// Whether `is_wrong` is true of a name written alone or as `property: alias`.
fn any_name(tree: &Tree, id: TreeId, is_wrong: impl Fn(&str) -> bool) -> bool {
    let written = tree.written(id).split_whitespace().collect::<String>();
    written.split(':').take(2).any(is_wrong)
}

#[derive(Debug)]
pub(crate) struct NoOutputNative {
    names: Selector,
}

impl NoOutputNative {
    pub(crate) fn new() -> Result<Self, String> {
        Ok(Self { names: output_names()? })
    }
}

impl Rule for NoOutputNative {
    fn check_typescript(&self, context: &mut TypeScriptContext<'_>) {
        let tree = context.tree();
        for name in tree.select(&self.names) {
            if any_name(tree, name, |name| NATIVE_EVENTS.contains(&name)) {
                context.report(
                    tree.span(name),
                    "Output bindings, including aliases, should not be named as standard DOM events",
                );
            }
        }
    }
}

#[derive(Debug)]
pub(crate) struct NoOutputOnPrefix {
    names: Selector,
    prefix: Regex,
}

impl NoOutputOnPrefix {
    pub(crate) fn new() -> Result<Self, String> {
        let prefix = Regex::new("^on([^a-z]|$)").map_err(|error| error.to_string())?;
        Ok(Self { names: output_names()?, prefix })
    }
}

impl Rule for NoOutputOnPrefix {
    fn check_typescript(&self, context: &mut TypeScriptContext<'_>) {
        let tree = context.tree();
        for name in tree.select(&self.names) {
            if any_name(tree, name, |name| self.prefix.is_match(name)) {
                context.report(
                    tree.span(name),
                    "Output bindings, including aliases, should not be named \"on\", nor prefixed \
                     with it (https://angular.dev/guide/components/outputs#choosing-event-names)",
                );
            }
        }
    }
}

/// `no-input-rename` and `no-output-rename`.
#[derive(Debug)]
pub(crate) struct NoRename {
    is_for_inputs: bool,
    allowed: Vec<String>,
    class_selectors: Selector,
    aliases: Selector,
    in_metadata: Selector,
}

impl NoRename {
    pub(crate) fn inputs(options: &Options) -> Result<Self, String> {
        known_options(options, &["allowedNames"])?;
        let alias = alias();
        let decorated =
            format!(":matches(PropertyDefinition, MethodDefinition[kind='set']) {INPUT}");
        let aliases = format!(
            "{decorated} > CallExpression > Literal, \
             {decorated} > CallExpression > TemplateLiteral > TemplateElement, \
             {decorated} > CallExpression > {alias}, \
             PropertyDefinition > CallExpression[callee.name='input'] > {alias}, \
             PropertyDefinition > CallExpression:has(MemberExpression[object.name='input']\
             [property.name='required']) > {alias}"
        );
        Self::new(true, names(options, "allowedNames")?, &aliases, "inputs")
    }

    pub(crate) fn outputs(options: &Options) -> Result<Self, String> {
        known_options(options, &[])?;
        Self::new(false, Vec::new(), &output_aliases(), "outputs")
    }

    fn new(
        is_for_inputs: bool,
        allowed: Vec<String>,
        aliases: &str,
        property: &str,
    ) -> Result<Self, String> {
        let selector = metadata_property("selector");
        let parse = |selector: &str| Selector::parse(selector, Language::TypeScript);
        Ok(Self {
            is_for_inputs,
            allowed,
            class_selectors: parse(&format!("{COMPONENT_OR_DIRECTIVE} {selector} {TEXT}"))?,
            aliases: parse(aliases)?,
            in_metadata: parse(&metadata_names(property))?,
        })
    }

    fn is_allowed(&self, names: &Names, property: &str, alias: &str) -> bool {
        if property == alias {
            return false;
        }
        let is_aria =
            self.is_for_inputs && ARIA_ATTRIBUTES.contains(&alias) && property == camel_case(alias);
        let is_directive = self.is_for_inputs && names.directive.as_deref() == Some(alias);
        is_aria
            || names.selectors.iter().any(|selector| {
                is_directive
                    || selector == alias
                    || format!("{selector}{}", capitalized(property)) == alias
            })
    }
}

/// What a class is selected by, which an alias may be.
#[derive(Default)]
struct Names {
    selectors: Vec<String>,
    /// The attribute of the last selector that had one, as in angular-eslint.
    directive: Option<String>,
}

impl Names {
    fn read(&mut self, selector: &str) {
        let attribute = selector.split_once('[').and_then(|(_, rest)| rest.split_once(']'));
        if let Some((attribute, _)) = attribute {
            self.directive = Some(attribute.to_owned());
        }
        self.selectors = without_brackets(selector).split(',').map(str::to_owned).collect();
    }
}

impl Rule for NoRename {
    fn check_typescript(&self, context: &mut TypeScriptContext<'_>) {
        let tree = context.tree();
        let ends = tree.nodes_of("ClassDeclaration").filter_map(|id| Some(tree.nodes.get(id)?.end));
        let class_ends = ends.collect::<BTreeSet<_>>();
        let mut names = Names::default();
        for id in 0..tree.nodes.len() {
            if class_ends.contains(&id) {
                names.selectors.clear();
            }
            if !matches!(tree.kind(id), "Literal" | "TemplateElement") {
                continue;
            }
            if self.class_selectors.matches(tree, id) {
                names.read(&tree.written(id));
            }
            let is_alias = self.aliases.matches(tree, id);
            let binding = if is_alias {
                property_of(tree, id).map(|property| (property, tree.written(id)))
            } else if self.in_metadata.matches(tree, id)
                && !tree.is_in_host_directives(tree.ancestor(id, 5))
            {
                let written = without_brackets(&tree.written(id));
                let mut parts = written.split(':').map(str::to_owned);
                parts.next().zip(parts.next().filter(|alias| !alias.is_empty()))
            } else {
                None
            };
            let Some((property, alias)) = binding else { continue };
            if self.allowed.contains(&alias) || self.is_allowed(&names, &property, &alias) {
                continue;
            }
            let message = if self.is_for_inputs {
                "Input bindings should not be aliased \
                 (https://angular.dev/guide/components/inputs#choosing-input-names)"
            } else {
                "Output bindings should not be aliased \
                 (https://angular.dev/guide/components/outputs#choosing-event-names)"
            };
            let fix = match property == alias {
                true if is_alias => remove_alias(context.source, tree, id),
                true => replace_text(tree, id, &property),
                false => None,
            };
            context.report_with(tree.span(id), message.to_owned(), fix.map(Remedy::Fix));
        }
    }
}

/// Removes an alias that repeats the name of its property, with the object it was alone in. `None`
/// where the code around it needs it.
fn remove_alias(source: &str, tree: &Tree, id: TreeId) -> Option<Fix> {
    let text = whole_text(tree, id)?;
    let parent = tree.parent(text)?;
    let option = Some(parent).filter(|it| tree.child(*it, "value") == Some(text));
    let argument = option.map_or(Some(text), |option| tree.parent(option))?;
    let call = tree.parent(argument).filter(|it| tree.kind(*it) == "CallExpression")?;
    let owner = tree.parent(call)?;
    let arguments = tree.children(call, "arguments").collect::<Vec<_>>();
    // The first argument of `input()` is the value of the property
    let index = usize::from(tree.callee_name(call) == Some("input"));
    if !matches!(tree.kind(owner), "Decorator" | "PropertyDefinition")
        || arguments.get(index) != Some(&argument)
    {
        return None;
    }
    let options = tree.children(argument, "properties").collect::<Vec<_>>();
    let removed = match option {
        Some(option) if options.len() > 1 => item_span(source, tree, &options, option)?,
        // `input<string>(undefined)` is not the same without its options
        _ if tree.identifier(*arguments.first()?) == Some("undefined") => return None,
        _ if index == 1 => item_span(source, tree, &arguments, argument)?,
        _ => {
            let span = tree.span(argument);
            let after = Span::new(span.end, tree.span(call).end).slice(source);
            (after.trim() == ")").then_some(span)?
        }
    };
    Some(Fix::replace(removed, ""))
}

/// An item of a list and the comma next to it.
fn item_span(source: &str, tree: &Tree, items: &[TreeId], item: TreeId) -> Option<Span> {
    let index = items.iter().position(|it| *it == item)?;
    let span = tree.span(item);
    if let Some(next) = items.get(index + 1) {
        return Some(Span::new(span.start, tree.span(*next).start));
    }
    let before = tree.span(*items.get(index.checked_sub(1)?)?).end;
    let between = Span::new(before, span.start).slice(source);
    let blank = u32::try_from(between.len() - between.trim_start().len()).ok()?;
    (between.trim() == ",").then(|| Span::new(before + blank, span.end))
}

/// The literal `id` is all of, without a `${}`.
fn whole_text(tree: &Tree, id: TreeId) -> Option<TreeId> {
    if tree.kind(id) != "TemplateElement" {
        return Some(id);
    }
    tree.parent(id).filter(|it| tree.children(*it, "expressions").next().is_none())
}

fn replace_text(tree: &Tree, id: TreeId, text: &str) -> Option<Fix> {
    let literal = whole_text(tree, id)?;
    let quote = if literal == id { '\'' } else { '`' };
    let is_plain = !text.contains(['\'', '`', '\\', '$']);
    is_plain.then(|| Fix::replace(tree.span(literal), format!("{quote}{text}{quote}")))
}

/// The name of the property or of the method an alias is for.
fn property_of(tree: &Tree, id: TreeId) -> Option<String> {
    let mut ancestors = std::iter::successors(tree.parent(id), |id| tree.parent(*id));
    let definition =
        ancestors.find(|id| matches!(tree.kind(*id), "PropertyDefinition" | "MethodDefinition"))?;
    tree.identifier(tree.child(definition, "key")?).map(str::to_owned)
}

fn without_brackets(text: &str) -> String {
    text.chars().filter(|it| !matches!(it, '[' | ']') && !it.is_whitespace()).collect()
}

fn capitalized(name: &str) -> String {
    let mut characters = name.chars();
    let first = characters.next().into_iter().flat_map(char::to_uppercase).collect::<String>();
    first + characters.as_str()
}

/// `aria-label` as `ariaLabel`.
fn camel_case(name: &str) -> String {
    let mut parts = name.split('-');
    let first = parts.next().unwrap_or_default().to_owned();
    parts.fold(first, |name, part| name + &capitalized(part))
}

const ARIA_ATTRIBUTES: [&str; 46] = [
    "aria-activedescendant",
    "aria-atomic",
    "aria-autocomplete",
    "aria-busy",
    "aria-checked",
    "aria-colcount",
    "aria-colindex",
    "aria-colspan",
    "aria-controls",
    "aria-current",
    "aria-describedby",
    "aria-details",
    "aria-disabled",
    "aria-dragged",
    "aria-dropeffect",
    "aria-errormessage",
    "aria-expanded",
    "aria-flowto",
    "aria-haspopup",
    "aria-hidden",
    "aria-invalid",
    "aria-label",
    "aria-labelledby",
    "aria-level",
    "aria-live",
    "aria-modal",
    "aria-multiline",
    "aria-multiselectable",
    "aria-orientation",
    "aria-owns",
    "aria-placeholder",
    "aria-posinset",
    "aria-pressed",
    "aria-readonly",
    "aria-relevant",
    "aria-required",
    "aria-rowcount",
    "aria-rowindex",
    "aria-rowspan",
    "aria-selected",
    "aria-setsize",
    "aria-sort",
    "aria-valuemax",
    "aria-valuemin",
    "aria-valuenow",
    "aria-valuetext",
];
