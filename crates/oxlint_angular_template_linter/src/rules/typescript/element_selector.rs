use std::sync::LazyLock;

use regex::Regex;
use serde_json::Value;

use super::{
    super::{
        Options,
        directive_names::compile,
        known_options, names,
        syntax_tree::{Tree, TreeId},
        text,
    },
    classes::{Decorator, readable},
};
use crate::{Rule, TypeScriptContext};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Element,
    Attribute,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Style {
    CamelCase,
    KebabCase,
}

/// `component-selector` and `directive-selector`.
#[derive(Debug)]
pub(crate) struct ElementSelector {
    decorator: &'static str,
    /// At most one per kind.
    expected: Vec<Expected>,
}

/// What selectors of a kind must be.
#[derive(Clone, Debug)]
struct Expected {
    kind: Kind,
    style: Style,
    prefixes: Vec<Prefix>,
}

#[derive(Clone, Debug)]
struct Prefix {
    written: String,
    regex: Regex,
}

impl ElementSelector {
    pub(crate) fn new(decorator: &'static str, options: &[Value]) -> Result<Self, String> {
        let expected = match options {
            [] => Vec::new(),
            [Value::Object(options)] => Expected::all(options)?,
            [Value::Array(items)] if matches!(items.len(), 1 | 2) => {
                let mut expected = Vec::new();
                for item in items {
                    let options =
                        item.as_object().filter(|it| it.get("type").is_some_and(Value::is_string));
                    let options =
                        options.ok_or("each entry must be an object with one \"type\"")?;
                    expected.extend(Expected::all(options)?);
                }
                expected
            }
            _ => return Err("takes an object, or an array of one or two".to_owned()),
        };
        if let [first, second] = expected.as_slice()
            && first.kind == second.kind
        {
            return Err("each \"type\" must be there once".to_owned());
        }
        Ok(Self { decorator, expected })
    }

    /// What applies to selectors, by the kind of the first when there are several to choose from.
    fn expected_of(&self, selectors: &[CssSelector]) -> Option<&Expected> {
        if let [only] = self.expected.as_slice() {
            return Some(only);
        }
        let first = selectors.first()?;
        let kind = if !first.attributes.is_empty() {
            Kind::Attribute
        } else if first.element.as_ref().is_some_and(|element| element != "*") {
            Kind::Element
        } else {
            return None;
        };
        self.expected.iter().find(|it| it.kind == kind)
    }

    fn check(&self, tree: &Tree, decorator: &Decorator<'_>, selector: TreeId) -> Option<String> {
        let is_text = matches!(tree.kind(selector), "Literal" | "TemplateLiteral");
        let source = tree.text(selector, "raw").map(str::to_owned);
        let source = source.unwrap_or_else(|| tree.written(selector));
        let selectors = CssSelector::parse(&source).filter(|_| is_text)?;
        let expected = self.expected_of(&selectors)?;
        let is_component = self.decorator == "Component";
        let guide = if is_component {
            " (https://angular.dev/style-guide#choosing-component-selectors)"
        } else {
            ""
        };
        let is_kebab_forced =
            is_component && expected.style != Style::KebabCase && is_in_shadow_dom(tree, decorator);
        let style = if is_kebab_forced { Style::KebabCase } else { expected.style };
        let shadow_dom = || {
            "The selector of a ShadowDom-encapsulated component should be `kebab-case` \
             (https://github.com/angular-eslint/angular-eslint/issues/534)"
                .to_owned()
        };
        let has_hyphen = |it: &CssSelector| it.element.as_ref().is_some_and(|it| it.contains('-'));
        if is_kebab_forced && !selectors.iter().any(has_hyphen) {
            return Some(shadow_dom());
        }
        let found = selectors.iter().flat_map(|it| it.of_kind(expected.kind)).collect::<Vec<_>>();
        let has_any = |test: &dyn Fn(&Prefix, &str) -> bool| {
            expected.prefixes.is_empty()
                || found.iter().any(|it| expected.prefixes.iter().any(|prefix| test(prefix, it)))
        };
        let written = expected.prefixes.iter().map(|it| it.written.clone()).collect::<Vec<_>>();
        let prefixes = readable(&written);
        let has_prefix = has_any(&|prefix, it| prefix.starts(it, style));
        if found.is_empty() {
            let kind = if expected.kind == Kind::Element { "element" } else { "attribute" };
            Some(format!("The selector should be used as an {kind}{guide}"))
        } else if !has_any(&|prefix, it| !prefix.regex.replace(it, "").is_empty()) {
            Some(format!("There should be a selector after the {prefixes} prefix"))
        } else if !found.iter().any(|it| style.accepts(it)) {
            Some(if is_kebab_forced {
                shadow_dom()
            } else if is_component && !has_prefix {
                let guide = guide.trim_matches([' ', '(', ')']);
                format!(
                    "The selector should be {} and start with one of these prefixes: {prefixes} \
                     ({guide} and {guide})",
                    style.name()
                )
            } else {
                format!("The selector should be {}{guide}", style.name())
            })
        } else if !has_prefix {
            Some(format!("The selector should start with one of these prefixes: {prefixes}{guide}"))
        } else {
            None
        }
    }
}

impl Rule for ElementSelector {
    fn check_typescript(&self, context: &mut TypeScriptContext<'_>) {
        let tree = context.tree();
        for decorator in tree.class_decorators(&[self.decorator]) {
            if let Some(selector) = decorator.property("selector")
                && let Some(message) = self.check(tree, &decorator, selector)
            {
                context.report(tree.span(selector), message);
            }
        }
    }
}

fn is_in_shadow_dom(tree: &Tree, decorator: &Decorator<'_>) -> bool {
    let name = |id: TreeId, name| tree.identifier(tree.child(id, name)?);
    decorator.property("encapsulation").is_some_and(|value| {
        name(value, "object") == Some("ViewEncapsulation")
            && name(value, "property") == Some("ShadowDom")
    })
}

impl Expected {
    /// One for each `type` of an object of options.
    fn all(options: &Options) -> Result<Vec<Self>, String> {
        known_options(options, &["type", "prefix", "style"])?;
        let types = match options.get("type") {
            Some(Value::Array(_)) => names(options, "type")?,
            _ => vec![text(options, "type")?.ok_or("needs a \"type\"")?],
        };
        let style = match text(options, "style")?.as_deref() {
            Some("camelCase") => Style::CamelCase,
            Some("kebab-case") => Style::KebabCase,
            _ => return Err("\"style\" must be \"camelCase\" or \"kebab-case\"".to_owned()),
        };
        let prefixes = match options.get("prefix") {
            Some(Value::Array(_)) => names(options, "prefix")?,
            Some(_) => text(options, "prefix")?.filter(|it| !it.is_empty()).into_iter().collect(),
            None => vec!["app".to_owned()],
        };
        let prefixes = prefixes.into_iter().map(Prefix::new).collect::<Result<Vec<_>, _>>()?;
        let mut kinds = types
            .iter()
            .map(|kind| match kind.as_str() {
                "element" => Ok(Kind::Element),
                "attribute" => Ok(Kind::Attribute),
                _ => Err("\"type\" must be \"element\" or \"attribute\"".to_owned()),
            })
            .collect::<Result<Vec<_>, _>>()?;
        kinds.dedup();
        Ok(kinds.into_iter().map(|kind| Self { kind, style, prefixes: prefixes.clone() }).collect())
    }
}

impl Prefix {
    /// A prefix is a regular expression, as in angular-eslint.
    fn new(written: String) -> Result<Self, String> {
        let regex = compile(&format!(r"^\[?({written})"), "")
            .map_err(|error| format!("\"prefix\": {error}"))?;
        Ok(Self { written, regex })
    }

    fn starts(&self, selector: &str, style: Style) -> bool {
        if self.written.is_empty() {
            return true;
        }
        let Some(found) = self.regex.find(selector) else { return false };
        let rest = selector.get(found.end()..).unwrap_or_default();
        rest.chars().next().is_none_or(|next| match style {
            Style::CamelCase => next.to_uppercase().eq([next]),
            Style::KebabCase => next == '-',
        })
    }
}

impl Style {
    fn name(self) -> &'static str {
        match self {
            Self::CamelCase => "camelCase",
            Self::KebabCase => "kebab-case",
        }
    }

    fn accepts(self, selector: &str) -> bool {
        match self {
            Self::CamelCase => {
                let is_in = |it: u8| it.is_ascii_alphanumeric() || matches!(it, b'[' | b']');
                !selector.is_empty() && selector.bytes().all(is_in)
            }
            Self::KebabCase => selector.split('-').all(|part| {
                let is_in = |it: u8| it.is_ascii_lowercase() || it.is_ascii_digit();
                !part.is_empty() && part.bytes().all(is_in)
            }),
        }
    }
}

/// The parts of a selector the compiler reads: `:not(`, a name, an attribute, `)` and `,`.
static PARTS: LazyLock<Option<Regex>> = LazyLock::new(|| {
    Regex::new(
        r#"(?x)
        (?<not> :not\( )
        | (?<name> [.\#]?[-A-Za-z0-9_]+ )
        | \[ (?<attribute> [-.A-Za-z0-9_*\\$]+ )
          (?: = (?: "(?<double>[^\]"']*)" | '(?<single>[^\]"']*)' | (?<bare>[^\]"']*) ) )? \]
        | (?<close> \) )
        | (?<comma> \s*,\s* )
        "#,
    )
    .ok()
});

/// One of the selectors of a directive, without what is in its `:not()`.
#[derive(Debug, Default)]
struct CssSelector {
    element: Option<String>,
    /// Names, each with its value after it.
    attributes: Vec<String>,
    has_classes: bool,
    has_not: bool,
}

impl CssSelector {
    /// Reads selectors as Angular does. `None` for what it refuses.
    fn parse(source: &str) -> Option<Vec<Self>> {
        let mut selectors = Vec::new();
        let mut current = Self::default();
        let mut is_in_not = false;
        for part in PARTS.as_ref()?.captures_iter(source) {
            if part.name("not").is_some() {
                if is_in_not {
                    return None;
                }
                is_in_not = true;
                current.has_not = true;
            } else if part.name("close").is_some() {
                is_in_not = false;
            } else if part.name("comma").is_some() {
                if is_in_not {
                    return None;
                }
                selectors.push(std::mem::take(&mut current).ended());
            } else if is_in_not {
            } else if let Some(name) = part.name("name") {
                let name = name.as_str();
                if let Some(id) = name.strip_prefix('#') {
                    current.attributes.extend(["id".to_owned(), id.to_lowercase()]);
                } else if name.starts_with('.') {
                    current.has_classes = true;
                } else {
                    current.element = Some(name.to_owned());
                }
            } else if let Some(name) = part.name("attribute") {
                let values = ["double", "single", "bare"];
                let value = values.iter().find_map(|it| part.name(it));
                let value = value.map_or("", |value| value.as_str()).to_lowercase();
                current.attributes.extend([name.as_str().replace('\\', ""), value]);
            }
        }
        selectors.push(current.ended());
        Some(selectors)
    }

    fn ended(mut self) -> Self {
        if self.has_not && self.element.is_none() && !self.has_classes && self.attributes.is_empty()
        {
            self.element = Some("*".to_owned());
        }
        self
    }

    fn of_kind(&self, kind: Kind) -> &[String] {
        match kind {
            Kind::Element => self.element.as_slice(),
            Kind::Attribute => &self.attributes,
        }
    }
}
