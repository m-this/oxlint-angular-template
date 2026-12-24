use serde_json::Value;

use super::{
    known_options,
    selector::{Language, Selector},
    syntax_tree::Tree,
    text,
};
use crate::{Context, Rule, TypeScriptContext};

/// The rule of ESLint, with selectors on the tree angular-eslint makes of a template, or on the
/// one typescript-eslint makes of a TypeScript file.
#[derive(Debug)]
pub(crate) struct NoRestrictedSyntax {
    restrictions: Vec<Restriction>,
}

#[derive(Debug)]
struct Restriction {
    selector: Selector,
    message: String,
}

impl NoRestrictedSyntax {
    pub(crate) fn for_templates(options: &[Value]) -> Result<Self, String> {
        Self::new(options, Language::Template)
    }

    pub(crate) fn for_typescript(options: &[Value]) -> Result<Self, String> {
        Self::new(options, Language::TypeScript)
    }

    fn new(options: &[Value], language: Language) -> Result<Self, String> {
        let restrictions = options.iter().map(|option| Restriction::new(option, language));
        Ok(Self { restrictions: restrictions.collect::<Result<_, _>>()? })
    }
}

impl Restriction {
    fn new(option: &Value, language: Language) -> Result<Self, String> {
        let (selector, message) = match option {
            Value::String(selector) => (selector.clone(), None),
            Value::Object(options) => {
                known_options(options, &["selector", "message"])?;
                let selector = text(options, "selector")?
                    .ok_or_else(|| "a restriction must have a \"selector\"".to_owned())?;
                (selector, text(options, "message")?.filter(|message| !message.is_empty()))
            }
            _ => return Err("takes selectors, or objects with a \"selector\"".to_owned()),
        };
        let message = message.unwrap_or_else(|| format!("Using '{selector}' is not allowed."));
        let selector = Selector::parse(&selector, language).map_err(|problem| {
            let is_for_code = language == Language::Template
                && Selector::parse(&selector, Language::TypeScript).is_ok();
            let hint = if is_for_code { ". \"eslint/no-restricted-syntax\" takes it" } else { "" };
            format!("the selector \"{selector}\": {problem}{hint}")
        })?;
        Ok(Self { selector, message })
    }
}

impl Rule for NoRestrictedSyntax {
    fn check_template(&self, context: &mut Context<'_, '_>) {
        if self.restrictions.is_empty() {
            return;
        }
        let tree = Tree::new(context);
        for restriction in &self.restrictions {
            for id in tree.select(&restriction.selector) {
                if let Some(span) = tree.nodes.get(id).and_then(|node| node.span) {
                    context.report(
                        span,
                        restriction.message.as_str(),
                        "The configuration of this rule forbids it",
                    );
                }
            }
        }
    }

    fn check_typescript(&self, context: &mut TypeScriptContext<'_>) {
        for restriction in &self.restrictions {
            let tree = context.tree();
            for id in tree.select(&restriction.selector) {
                context.report(tree.span(id), restriction.message.as_str());
            }
        }
    }
}

#[cfg(test)]
#[path = "no_restricted_syntax_tests.rs"]
mod tests;
