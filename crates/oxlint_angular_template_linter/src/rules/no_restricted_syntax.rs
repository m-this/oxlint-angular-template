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
    /// Without it when the selector is only for TypeScript.
    in_template: Option<Selector>,
    /// Without it when the selector is only for templates.
    in_typescript: Option<Selector>,
    message: String,
}

impl NoRestrictedSyntax {
    pub(crate) fn new(options: &[Value]) -> Result<Self, String> {
        let restrictions = options.iter().map(Restriction::new).collect::<Result<_, _>>()?;
        Ok(Self { restrictions })
    }
}

impl Restriction {
    fn new(option: &Value) -> Result<Self, String> {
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
        let parse = |language| Selector::parse(&selector, language);
        let (in_template, in_typescript) = (parse(Language::Template), parse(Language::TypeScript));
        if let (Err(template), Err(typescript)) = (&in_template, &in_typescript) {
            let problem = if template == typescript {
                template.clone()
            } else {
                format!("for a template, {template}; for TypeScript, {typescript}")
            };
            return Err(format!("the selector \"{selector}\": {problem}"));
        }
        Ok(Self { in_template: in_template.ok(), in_typescript: in_typescript.ok(), message })
    }
}

impl Rule for NoRestrictedSyntax {
    fn check_template(&self, context: &mut Context<'_, '_>) {
        if self.restrictions.iter().all(|restriction| restriction.in_template.is_none()) {
            return;
        }
        let tree = Tree::new(context);
        for restriction in &self.restrictions {
            for id in restriction.in_template.iter().flat_map(|selector| tree.select(selector)) {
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
            let Some(selector) = &restriction.in_typescript else { continue };
            let tree = context.tree();
            for id in tree.select(selector) {
                context.report(tree.span(id), restriction.message.as_str());
            }
        }
    }
}

#[cfg(test)]
#[path = "no_restricted_syntax_tests.rs"]
mod tests;
