use serde_json::Value;

use super::{known_options, selector::Selector, syntax_tree::Tree, text};
use crate::{Context, Rule};

/// The rule of ESLint, with selectors on the tree angular-eslint makes of a template.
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
        let selector = Selector::parse(&selector)
            .map_err(|problem| format!("the selector \"{selector}\": {problem}"))?;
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
            for (id, node) in tree.nodes.iter().enumerate() {
                if let Some(span) = node.span
                    && restriction.selector.matches(&tree, id)
                {
                    context.report(
                        span,
                        restriction.message.as_str(),
                        "The configuration of this rule forbids it",
                    );
                }
            }
        }
    }
}

#[cfg(test)]
#[path = "no_restricted_syntax_tests.rs"]
mod tests;
