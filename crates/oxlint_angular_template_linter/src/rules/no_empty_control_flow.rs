use oxlint_angular_template_syntax::{
    Span, Template,
    ast::{AngularBlock, AngularBlockKind, NodeId, NodeKind},
};

use crate::{Context, Rule};

/// `@if (a) {}`, often left by an unfinished change.
#[derive(Debug)]
pub(crate) struct NoEmptyControlFlow;

impl Rule for NoEmptyControlFlow {
    fn check_template(&self, context: &mut Context<'_, '_>) {
        let template = context.template;
        for (id, block) in template.blocks() {
            match block.kind {
                AngularBlockKind::If
                | AngularBlockKind::ElseIf
                | AngularBlockKind::Else
                | AngularBlockKind::For
                | AngularBlockKind::Empty
                    if is_empty(template, id, block) =>
                {
                    report(block, context);
                }
                AngularBlockKind::Switch => check_switch(id, block, context),
                _ => {}
            }
        }
    }
}

fn check_switch(id: NodeId, switch: &AngularBlock<'_>, context: &mut Context<'_, '_>) {
    let template = context.template;
    let cases = template.root.children(id).filter_map(|(id, node)| match &node.kind {
        NodeKind::AngularBlock(block)
            if matches!(block.kind, AngularBlockKind::Case | AngularBlockKind::Default) =>
        {
            Some((id, &**block))
        }
        _ => None,
    });
    let mut has_cases = false;
    // `@case (1) @case (2) { }`: the cases without a body share the next one
    let mut first_of_group = None;
    for (id, case) in cases {
        has_cases = true;
        let first = *first_of_group.get_or_insert(case);
        if case.close.is_some() {
            if is_empty(template, id, case) {
                report(first, context);
            }
            first_of_group = None;
        }
    }
    if !has_cases {
        report(switch, context);
    }
}

fn is_empty(template: &Template<'_>, id: NodeId, block: &AngularBlock<'_>) -> bool {
    let Some(close) = block.close else { return false };
    // Angular drops the comments: next to each other and nothing else, they leave the block empty
    template.root.children(id).all(|(_, child)| matches!(child.kind, NodeKind::Comment(_)))
        || Span::new(block.open.end, close.start).slice(template.source).trim().is_empty()
}

fn report(block: &AngularBlock<'_>, context: &mut Context<'_, '_>) {
    context.report(
        Span::new(block.open.start, block.name.end),
        "Unexpected empty control flow block.",
        "Remove it, or write what it should show",
    );
}

#[cfg(test)]
#[path = "no_empty_control_flow_tests.rs"]
mod tests;
