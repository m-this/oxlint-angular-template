use oxlint_angular_template_syntax::ast::{Namespace, NodeKind};

use crate::{Context, Rule};

/// `<a>` in `<a>` and `<p>` in `<p>`, which browsers take out of each other.
#[derive(Debug)]
pub(crate) struct NoNestedTags;

/// What a node is in.
#[derive(Clone, Copy, Default)]
struct Ancestors {
    has_paragraph: bool,
    has_link: bool,
}

impl Rule for NoNestedTags {
    fn check_template(&self, context: &mut Context<'_, '_>) {
        let nodes = &context.template.root.nodes;
        // Nodes come after their parent
        let mut ancestors_of_children = Vec::<Ancestors>::with_capacity(nodes.len());
        for node in nodes {
            let parent = node.parent.and_then(|parent| ancestors_of_children.get(parent.index()));
            let ancestors = parent.copied().unwrap_or_default();
            let mut of_children = ancestors;
            if let NodeKind::Element(element) = &node.kind
                && element.namespace == Namespace::Html
            {
                let is_nested = match element.key {
                    "p" => std::mem::replace(&mut of_children.has_paragraph, true),
                    "a" => std::mem::replace(&mut of_children.has_link, true),
                    // It is rendered somewhere else
                    "ng-template" => {
                        of_children = Ancestors::default();
                        false
                    }
                    _ => false,
                };
                if is_nested {
                    let tag = context.text(element.name);
                    context.report(
                        element.start_tag,
                        message(tag),
                        "Use another element for one of them",
                    );
                }
            }
            ancestors_of_children.push(of_children);
        }
    }
}

fn message(tag: &str) -> String {
    format!(
        "<{tag}> elements must not be nested! This breaks angular incremental hydration as all browsers will convert \"<{tag}>1<{tag}>2</{tag}>3</{tag}>\" into \"<{tag}>1</{tag}><{tag}>2</{tag}>3\", creating a DOM mismatch between SSR and Angular"
    )
}

#[cfg(test)]
#[path = "no_nested_tags_tests.rs"]
mod tests;
