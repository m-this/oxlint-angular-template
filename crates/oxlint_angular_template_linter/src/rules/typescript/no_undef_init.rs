use oxlint_angular_template_syntax::Span;

use super::super::syntax_tree::{Tree, TreeId};
use crate::{Fix, Remedy, Rule, TypeScriptContext};

#[derive(Debug)]
pub(crate) struct NoUndefInit;

impl Rule for NoUndefInit {
    fn check_typescript(&self, context: &mut TypeScriptContext<'_>) {
        let tree = context.tree();
        for declarator in tree.nodes_of("VariableDeclarator") {
            let kind = tree.parent(declarator).and_then(|parent| tree.text(parent, "kind"));
            let init = tree.child(declarator, "init").and_then(|init| tree.identifier(init));
            let Some(target) = tree.child(declarator, "id") else { continue };
            if init != Some("undefined")
                || !matches!(kind, Some("let" | "var"))
                || is_undefined_declared(tree, declarator)
            {
                continue;
            }
            let removed = Span::new(tree.span(target).end, tree.span(declarator).end);
            let has_comment = context
                .comments()
                .iter()
                .any(|it| removed.start <= it.span.start && it.span.end <= removed.end);
            // A `var` of a loop keeps its value from one turn to the next
            let is_fixable =
                kind == Some("let") && tree.kind(target) == "Identifier" && !has_comment;
            let name = context.text(tree.span(target));
            context.report_with(
                tree.span(declarator),
                format!("It's not necessary to initialize '{name}' to undefined."),
                is_fixable.then(|| Remedy::Fix(Fix::replace(removed, ""))),
            );
        }
    }
}

/// Whether code around `id` has a variable or a parameter named `undefined`.
fn is_undefined_declared(tree: &Tree, id: TreeId) -> bool {
    let mut around = std::iter::successors(tree.parent(id), |id| tree.parent(*id));
    around.any(|scope| {
        let declarations = tree
            .children(scope, "body")
            .flat_map(|it| tree.children(it, "declarations").filter_map(|it| tree.child(it, "id")));
        let mut names = tree.children(scope, "params").chain(declarations);
        names.any(|name| tree.identifier(name) == Some("undefined"))
    })
}
