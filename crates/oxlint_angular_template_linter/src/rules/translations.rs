//! Which parts of a template its `i18n` attributes mark for translation.

use oxlint_angular_template_syntax::{
    Template,
    ast::{AngularAttribute, AttributeKind, Element, NodeId, NodeKind},
};

/// Whether each node is an element marked with `i18n`, or is in one, by the index of its [`NodeId`].
pub(super) fn translated_nodes(template: &Template<'_>) -> Vec<bool> {
    let nodes = &template.root.nodes;
    // Nodes come after their parent
    let mut translated = Vec::with_capacity(nodes.len());
    for (index, node) in nodes.iter().enumerate() {
        let parent = node.parent.and_then(|parent| translated.get(parent.index()));
        let is_marked = match &node.kind {
            NodeKind::Element(element) => {
                has_message(element) && has_content(template, NodeId::from_index(index))
            }
            _ => false,
        };
        translated.push(is_marked || parent.copied().unwrap_or(false));
    }
    translated
}

fn has_message(element: &Element<'_>) -> bool {
    element.attributes.iter().any(|attribute| {
        matches!(&attribute.kind, AttributeKind::Angular(kind @ AngularAttribute::I18n)
            if kind.target(attribute.name).is_empty())
    })
}

fn has_content(template: &Template<'_>, id: NodeId) -> bool {
    template.root.children(id).any(|(_, child)| !matches!(child.kind, NodeKind::Comment(_)))
}
