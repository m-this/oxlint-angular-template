//! What the Angular compiler refuses in a template it can parse, as far as the template alone
//! tells. The messages are the compiler's.

use oxlint_angular_template_syntax::{
    Span, Template,
    ast::{Node, NodeId, NodeKind},
};

mod attributes;
mod blocks;

/// Something the compiler refuses.
#[derive(Debug)]
pub(crate) struct Refusal {
    pub(crate) span: Span,
    pub(crate) message: String,
}

#[derive(Debug, Default)]
struct Refusals(Vec<Refusal>);

impl Refusals {
    fn add(&mut self, span: Span, message: impl Into<String>) {
        self.0.push(Refusal { span, message: message.into() });
    }
}

/// How the compiler reads the content of a node.
#[derive(Clone, Copy, Debug, Default)]
struct Content {
    /// Not at all, or as plain text.
    is_skipped: bool,
    /// In an element marked with `i18n`.
    is_translated: bool,
}

pub(crate) fn check(template: &Template<'_>) -> Vec<Refusal> {
    let mut refusals = Refusals::default();
    let nodes = &template.root.nodes;
    // A node comes after its parent
    let mut contents = Vec::<Content>::with_capacity(nodes.len());
    for (index, node) in nodes.iter().enumerate() {
        let parent = node.parent.and_then(|parent| contents.get(parent.index()));
        let mut content = parent.copied().unwrap_or_default();
        if !content.is_skipped {
            let id = NodeId::from_index(index);
            content = check_node(template, id, node, content, &mut refusals);
        }
        contents.push(content);
    }
    refusals.0
}

/// Checks a node found in `around`, and tells what its own content is.
fn check_node(
    template: &Template<'_>,
    id: NodeId,
    node: &Node<'_>,
    around: Content,
    refusals: &mut Refusals,
) -> Content {
    let mut content = around;
    match &node.kind {
        NodeKind::Element(element) => {
            let has_attribute =
                |name| element.attributes.iter().any(|it| it.name.slice(template.source) == name);
            if has_attribute("i18n") && has_message(template, id) {
                if around.is_translated {
                    refusals.add(
                        element.start_tag,
                        "Cannot mark an element as translatable inside of a translatable section. Please remove the nested i18n marker.",
                    );
                }
                content.is_translated = true;
            }
            if matches!(element.key, "script" | "style") {
                content.is_skipped = true;
            } else {
                attributes::check(template, element, refusals);
                content.is_skipped = has_attribute("ngNonBindable");
            }
        }
        NodeKind::AngularBlock(block) => blocks::check(template, id, block, refusals),
        NodeKind::AngularLetDeclaration(declaration) if declaration.value.is_empty() => {
            refusals.add(node.span, "@let declaration value cannot be empty");
        }
        NodeKind::AngularIcu(_) => content.is_skipped = true,
        _ => {}
    }
    content
}

/// Whether an element has something to translate.
fn has_message(template: &Template<'_>, element: NodeId) -> bool {
    template.root.children(element).any(|(_, child)| !matches!(child.kind, NodeKind::Comment(_)))
}

#[cfg(test)]
#[path = "compiler_tests.rs"]
mod tests;
