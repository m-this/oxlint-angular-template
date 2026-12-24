use oxc_ast::ast::{BinaryOperator, Expression, UnaryOperator};
use oxlint_angular_template_syntax::{
    Code, Span,
    ast::{AngularBlock, AngularBlockKind, AngularBlockParameterKind, NodeId, NodeKind},
};

use super::expressions::{are_equivalent, is_number};
use crate::{Context, Rule};

/// `@if (a.length === 0) {}` next to `@for (b of a; …) {}`, which `@empty` does.
#[derive(Debug)]
pub(crate) struct PreferAtEmpty;

impl Rule for PreferAtEmpty {
    fn check_template(&self, context: &mut Context<'_, '_>) {
        let parents = context.template.root.nodes.iter().enumerate();
        for (index, _) in parents.filter(|(_, node)| node.first_child.is_some()) {
            let mut previous = None;
            for sibling in siblings(context, NodeId::from_index(index)) {
                let current = sibling.and_then(|sibling| ListBlock::new(context, &sibling));
                if let Some(current) = &current
                    && let Some(name) = replaced_by_empty(previous.as_ref(), current)
                {
                    context.report(
                        name,
                        "Prefer using `@for (...) {...} @empty {...}`.",
                        "`@empty` is shown when there is nothing to loop on",
                    );
                }
                previous = current;
            }
        }
    }
}

/// A block and the ones connected to it.
struct Sibling<'t, 'a> {
    block: &'t AngularBlock<'a>,
    branches: Vec<(NodeId, AngularBlockKind)>,
}

/// The children of `parent` that render something: `@if`, `@for`, and `None` for the others.
fn siblings<'t, 'a>(context: &Context<'t, 'a>, parent: NodeId) -> Vec<Option<Sibling<'t, 'a>>> {
    let mut siblings = Vec::<Option<Sibling<'t, 'a>>>::new();
    for (id, node) in context.template.root.children(parent) {
        match &node.kind {
            NodeKind::Comment(_) => {}
            // Angular drops the spaces after a block, `&nbsp;` included
            NodeKind::Text(_)
                if context.text(node.span).replace("&nbsp;", "").trim().is_empty() => {}
            NodeKind::AngularBlock(block)
                if matches!(block.kind, AngularBlockKind::If | AngularBlockKind::For) =>
            {
                siblings.push(Some(Sibling { block, branches: vec![(id, block.kind)] }));
            }
            NodeKind::AngularBlock(block) if block.connected => {
                if let Some(Some(sibling)) = siblings.last_mut() {
                    sibling.branches.push((id, block.kind));
                }
            }
            _ => siblings.push(None),
        }
    }
    siblings
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ListBlockKind {
    For,
    IfEmpty,
    IfEmptyElse,
    IfNotEmpty,
    IfNotEmptyElse,
}

/// A `@for`, or an `@if` on the length of a list.
struct ListBlock<'t, 'a> {
    kind: ListBlockKind,
    name: Span,
    list: &'t Expression<'a>,
    /// The `@for` alone in the branch for a list that is not empty.
    inner_for: Option<&'t Expression<'a>>,
}

impl<'t, 'a> ListBlock<'t, 'a> {
    fn new(context: &Context<'t, 'a>, sibling: &Sibling<'t, 'a>) -> Option<Self> {
        let block = sibling.block;
        let name = Span::new(block.open.start, block.name.end);
        if block.kind == AngularBlockKind::For {
            let list = for_list(context, block)?;
            return Some(Self { kind: ListBlockKind::For, name, list, inner_for: None });
        }
        let condition =
            without_pipes(context.template.first_code(block.parameters.first()?.span)?)?;
        let (list, is_empty) = length_test(condition)?;
        let (kind, branch) = match (is_empty, sibling.branches.as_slice()) {
            (true, [_]) => (ListBlockKind::IfEmpty, None),
            (true, [_, (other, AngularBlockKind::Else)]) => {
                (ListBlockKind::IfEmptyElse, Some(*other))
            }
            (true, _) | (false, []) => return None,
            (false, [(branch, _)]) => (ListBlockKind::IfNotEmpty, Some(*branch)),
            (false, [(branch, _), ..]) => (ListBlockKind::IfNotEmptyElse, Some(*branch)),
        };
        let inner_for = branch.and_then(|branch| only_for(context, branch));
        Some(Self { kind, name, list, inner_for })
    }

    fn loops_on_its_list(&self) -> bool {
        self.inner_for.is_some_and(|list| are_equivalent(list, self.list))
    }
}

/// The name of the `@if` that should be an `@empty`.
fn replaced_by_empty(
    previous: Option<&ListBlock<'_, '_>>,
    current: &ListBlock<'_, '_>,
) -> Option<Span> {
    use ListBlockKind::{For, IfEmpty, IfEmptyElse, IfNotEmpty, IfNotEmptyElse};
    if matches!(current.kind, IfEmptyElse | IfNotEmptyElse) {
        return current.loops_on_its_list().then_some(current.name);
    }
    let previous = previous.filter(|previous| are_equivalent(previous.list, current.list))?;
    match (previous.kind, current.kind) {
        (IfEmpty, For) => Some(previous.name),
        (For, IfEmpty) => Some(current.name),
        (IfNotEmpty, IfEmpty) => previous.loops_on_its_list().then_some(previous.name),
        (IfEmpty, IfNotEmpty) => current.loops_on_its_list().then_some(current.name),
        _ => None,
    }
}

/// The list of the `@for` in `branch`, when there is nothing else in it.
fn only_for<'t, 'a>(context: &Context<'t, 'a>, branch: NodeId) -> Option<&'t Expression<'a>> {
    let mut only = None;
    for (_, node) in context.template.root.children(branch) {
        match &node.kind {
            NodeKind::Comment(_) => {}
            NodeKind::Text(text) if text.is_whitespace_only() => {}
            NodeKind::AngularBlock(block) if block.kind == AngularBlockKind::For => {
                if only.replace(&**block).is_some() {
                    return None;
                }
            }
            NodeKind::AngularBlock(block)
                if block.connected && block.kind == AngularBlockKind::Empty => {}
            _ => return None,
        }
    }
    for_list(context, only?)
}

fn for_list<'t, 'a>(
    context: &Context<'t, 'a>,
    block: &AngularBlock<'a>,
) -> Option<&'t Expression<'a>> {
    let AngularBlockParameterKind::ForOf { expression, .. } = &block.parameters.first()?.kind
    else {
        return None;
    };
    without_pipes(context.template.first_code(*expression)?)
}

fn without_pipes<'t, 'a>(code: &'t Code<'a>) -> Option<&'t Expression<'a>> {
    code.pipelines.is_empty().then(|| code.expression())
}

/// What the condition reads the `length` of, and whether it is true when that is empty.
fn length_test<'t, 'a>(condition: &'t Expression<'a>) -> Option<(&'t Expression<'a>, bool)> {
    match condition {
        Expression::UnaryExpression(unary) if unary.operator == UnaryOperator::LogicalNot => {
            Some((length_owner(&unary.argument)?, true))
        }
        Expression::BinaryExpression(binary) => {
            let (length, is_reversed) = if is_number(&binary.right, 0.0) {
                (&binary.left, false)
            } else if is_number(&binary.left, 0.0) {
                (&binary.right, true)
            } else {
                return None;
            };
            let is_empty = match binary.operator {
                BinaryOperator::Equality | BinaryOperator::StrictEquality => true,
                BinaryOperator::Inequality | BinaryOperator::StrictInequality => false,
                BinaryOperator::GreaterThan if !is_reversed => false,
                BinaryOperator::LessThan if is_reversed => false,
                _ => return None,
            };
            Some((length_owner(length)?, is_empty))
        }
        _ => Some((length_owner(condition)?, false)),
    }
}

fn length_owner<'t, 'a>(expression: &'t Expression<'a>) -> Option<&'t Expression<'a>> {
    match expression {
        Expression::StaticMemberExpression(member)
            if member.property.name == "length" && !member.optional =>
        {
            Some(&member.object)
        }
        _ => None,
    }
}

#[cfg(test)]
#[path = "prefer_at_empty_tests.rs"]
mod tests;
