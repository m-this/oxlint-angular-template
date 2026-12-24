use oxc_ast::ast::{BinaryOperator, Expression, UnaryOperator};
use oxlint_angular_template_syntax::{
    Span,
    ast::{AngularBlock, AngularBlockKind, AngularBlockParameterKind, NodeId, NodeKind},
};

use super::expressions::{are_equivalent, is_number};
use crate::{Context, Edit, Fix, Rule};

/// `@if (a) {} @if (!a) {}`, where the second is the `@else` of the first.
#[derive(Debug)]
pub(crate) struct PreferAtElse;

impl Rule for PreferAtElse {
    fn check_template(&self, context: &mut Context<'_, '_>) {
        let template = context.template;
        let parents = template.root.nodes.iter().enumerate();
        for (index, _) in parents.filter(|(_, node)| node.first_child.is_some()) {
            let siblings = siblings(context, NodeId::from_index(index));
            // The second of the last pair that was fixed: merging it into the next `@if` too would
            // give two `@else`
            let mut turned_into_else = None;
            for pair in siblings.windows(2) {
                if let [Some(previous), Some(current)] = pair
                    && !previous.has_else_if
                    && !current.has_else_if
                    && let (Some(first), Some(second)) = (&previous.condition, &current.condition)
                    && are_opposite(first, second)
                {
                    let fix = (turned_into_else != Some(previous.block.id))
                        .then(|| merge(context, previous, current))
                        .flatten();
                    if fix.is_some() {
                        turned_into_else = Some(current.block.id);
                    }
                    context.report_fix(
                        current.name,
                        "Prefer using `@else` instead of a second `@if` clause.",
                        "This condition is the opposite of the one just before",
                        fix,
                    );
                }
            }
        }
    }
}

/// An `@if` and the blocks connected to it.
struct IfChain<'t, 'a> {
    name: Span,
    block: Block<'t, 'a>,
    else_block: Option<Block<'t, 'a>>,
    /// `None` when it has pipes, or could not be parsed.
    condition: Option<Condition<'t, 'a>>,
    has_else_if: bool,
}

#[derive(Clone, Copy)]
struct Block<'t, 'a> {
    id: NodeId,
    /// From `@` to `}`.
    span: Span,
    node: &'t AngularBlock<'a>,
}

/// The children of `parent` that render something: its `@if`s, and `None` for the others.
fn siblings<'t, 'a>(context: &Context<'t, 'a>, parent: NodeId) -> Vec<Option<IfChain<'t, 'a>>> {
    let mut siblings = Vec::<Option<IfChain<'t, 'a>>>::new();
    for (id, node) in context.template.root.children(parent) {
        match &node.kind {
            NodeKind::Comment(_)
            | NodeKind::ConditionalComment(_)
            | NodeKind::ConditionalStart(_)
            | NodeKind::ConditionalEnd => {}
            NodeKind::Text(text) if text.is_whitespace_only() => {}
            NodeKind::AngularBlock(block) if block.kind == AngularBlockKind::If => {
                siblings.push(Some(IfChain {
                    block: Block { id, span: node.span, node: block },
                    else_block: None,
                    name: Span::new(block.open.start, block.name.end),
                    condition: condition(context, block),
                    has_else_if: false,
                }));
            }
            NodeKind::AngularBlock(block) if block.connected => {
                if let Some(Some(chain)) = siblings.last_mut() {
                    if block.kind == AngularBlockKind::ElseIf {
                        chain.has_else_if = true;
                    } else if block.kind == AngularBlockKind::Else {
                        chain.else_block = Some(Block { id, span: node.span, node: block });
                    }
                }
            }
            _ => siblings.push(None),
        }
    }
    siblings
}

/// The edits that make `current` the `@else` of `previous`, when both are complete.
fn merge(
    context: &Context<'_, '_>,
    previous: &IfChain<'_, '_>,
    current: &IfChain<'_, '_>,
) -> Option<Fix> {
    let parameters = &current.block.node.parameters;
    // An `as` alias would not exist in the `@else`
    if parameters.iter().any(|it| matches!(it.kind, AngularBlockParameterKind::As { .. })) {
        return None;
    }
    if previous.else_block.is_some_and(|it| prevents_projection(context, [it, current.block]))
        || current.else_block.is_some_and(|it| prevents_projection(context, [previous.block, it]))
    {
        return None;
    }
    let body = |block: Block<'_, '_>| Some(Span::new(block.node.open.end, block.node.close?.start));
    let end_of_body = |block: Block<'_, '_>| {
        let close = block.node.close?;
        Some(Span::new(close.start, close.start))
    };
    let mut edits = Vec::new();
    if let Some(else_block) = current.else_block {
        // Rendered with `previous`, whose condition is the opposite
        let contents = context.text(body(else_block)?);
        edits.push(Edit::new(end_of_body(previous.block)?, contents));
        edits.push(Edit::new(Span::new(current.block.span.end, else_block.span.end), ""));
    }
    if let Some(else_block) = previous.else_block {
        let contents = context.text(body(current.block)?);
        edits.push(Edit::new(end_of_body(else_block)?, contents));
        edits.push(Edit::new(current.block.span, ""));
    } else {
        edits.push(Edit::new(current.block.node.open, "@else {"));
    }
    edits.sort_by_key(|edit| edit.span.start);
    Some(Fix(edits))
}

/// Content is only projected from a block with one root node, which two blocks in one may not be.
fn prevents_projection(context: &Context<'_, '_>, blocks: [Block<'_, '_>; 2]) -> bool {
    let root = &context.template.root;
    let mut nodes_count = 0;
    let mut has_element = false;
    for (_, node) in blocks.iter().flat_map(|block| root.children(block.id)) {
        match &node.kind {
            NodeKind::Comment(_) => {}
            NodeKind::Text(text) if text.is_whitespace_only() => {}
            kind => {
                nodes_count += 1;
                has_element |= matches!(kind, NodeKind::Element(_));
            }
        }
    }
    nodes_count > 1 && has_element
}

/// `left operator right`, or `left` and `!left` without a right side.
struct Condition<'t, 'a> {
    left: &'t Expression<'a>,
    comparison: Comparison<'t, 'a>,
}

enum Comparison<'t, 'a> {
    Truthy,
    Falsy,
    With(BinaryOperator, &'t Expression<'a>),
}

fn condition<'t, 'a>(
    context: &Context<'t, 'a>,
    block: &AngularBlock<'a>,
) -> Option<Condition<'t, 'a>> {
    let code = context.template.first_code(block.parameters.first()?.span)?;
    if !code.pipelines.is_empty() {
        return None;
    }
    Some(match code.expression() {
        Expression::BinaryExpression(binary) => Condition {
            left: &binary.left,
            comparison: Comparison::With(binary.operator, &binary.right),
        },
        Expression::UnaryExpression(unary) if unary.operator == UnaryOperator::LogicalNot => {
            Condition { left: &unary.argument, comparison: Comparison::Falsy }
        }
        expression => Condition { left: expression, comparison: Comparison::Truthy },
    })
}

fn are_opposite(a: &Condition<'_, '_>, b: &Condition<'_, '_>) -> bool {
    match (&a.comparison, &b.comparison) {
        (Comparison::Truthy, Comparison::Falsy) | (Comparison::Falsy, Comparison::Truthy) => {
            are_equivalent(a.left, b.left)
        }
        (Comparison::With(operator, a_right), Comparison::With(other, b_right)) => {
            (opposite(*operator) == Some(*other)
                && are_equivalent(a.left, b.left)
                && are_equivalent(a_right, b_right))
                || are_opposite_lengths(a, b)
        }
        _ => false,
    }
}

fn opposite(operator: BinaryOperator) -> Option<BinaryOperator> {
    Some(match operator {
        BinaryOperator::Equality => BinaryOperator::Inequality,
        BinaryOperator::Inequality => BinaryOperator::Equality,
        BinaryOperator::StrictEquality => BinaryOperator::StrictInequality,
        BinaryOperator::StrictInequality => BinaryOperator::StrictEquality,
        BinaryOperator::LessThan => BinaryOperator::GreaterEqualThan,
        BinaryOperator::GreaterEqualThan => BinaryOperator::LessThan,
        BinaryOperator::GreaterThan => BinaryOperator::LessEqualThan,
        BinaryOperator::LessEqualThan => BinaryOperator::GreaterThan,
        _ => return None,
    })
}

/// `a.length === 0` and `a.length > 0`: a length is never negative.
fn are_opposite_lengths(a: &Condition<'_, '_>, b: &Condition<'_, '_>) -> bool {
    match (length_test(a), length_test(b)) {
        (Some((a, a_is_empty)), Some((b, b_is_empty))) => {
            a_is_empty != b_is_empty && are_equivalent(a, b)
        }
        _ => false,
    }
}

/// What the condition reads the `length` of, and whether it is true when that is empty.
fn length_test<'t, 'a>(condition: &Condition<'t, 'a>) -> Option<(&'t Expression<'a>, bool)> {
    let Comparison::With(operator, right) = condition.comparison else { return None };
    let (length, is_empty) = match operator {
        BinaryOperator::Equality | BinaryOperator::StrictEquality => {
            let is_reversed = is_number(condition.left, 0.0);
            let (length, zero) =
                if is_reversed { (right, condition.left) } else { (condition.left, right) };
            (is_number(zero, 0.0).then_some(length)?, true)
        }
        BinaryOperator::GreaterThan => (is_number(right, 0.0).then_some(condition.left)?, false),
        BinaryOperator::LessThan => (is_number(condition.left, 0.0).then_some(right)?, false),
        _ => return None,
    };
    match length {
        Expression::StaticMemberExpression(member) if member.property.name == "length" => {
            Some((&member.object, is_empty))
        }
        _ => None,
    }
}
