use oxlint_angular_template_syntax::{
    ExpressionKind, Span, Template,
    ast::{
        AngularBlock, AngularBlockKind, AngularBlockParameter, AngularBlockParameterKind, Node,
        NodeId, NodeKind,
    },
};

use super::{Refusals, is_empty};

const FOR_VARIABLES: [&str; 6] = ["$index", "$first", "$last", "$even", "$odd", "$count"];

pub(super) fn check(
    template: &Template<'_>,
    id: NodeId,
    block: &AngularBlock<'_>,
    refusals: &mut Refusals,
) {
    let node = &template.root[id];
    check_parameters(template, block, refusals);
    match block.kind {
        AngularBlockKind::If => {
            check_condition(template, block, refusals);
            check_else(&connected_blocks(template, node), refusals);
        }
        AngularBlockKind::ElseIf if block.connected => check_condition(template, block, refusals),
        AngularBlockKind::For => {
            check_for(template, block, refusals);
            check_empty(&connected_blocks(template, node), refusals);
        }
        AngularBlockKind::Switch => check_switch(template, id, block, refusals),
        AngularBlockKind::Defer => check_defer(&connected_blocks(template, node), refusals),
        // Their content is not described enough here
        AngularBlockKind::Boundary | AngularBlockKind::Content => {}
        _ if block.connected || is_in_switch(template, node) => {}
        _ => {
            let name = block.name.slice(template.source);
            let message = match block.kind {
                AngularBlockKind::Else | AngularBlockKind::ElseIf => {
                    format!("@{name} block can only be used after an @if or @else if block.")
                }
                AngularBlockKind::Empty => {
                    format!("@{name} block can only be used after an @for block.")
                }
                AngularBlockKind::Placeholder | AngularBlockKind::Loading => {
                    format!("@{name} block can only be used after an @defer block.")
                }
                AngularBlockKind::Error => {
                    format!("@{name} block can only be used after an @defer or @boundary block.")
                }
                _ => format!("Unrecognized block @{name}."),
            };
            refusals.add(block.open, message);
        }
    }
}

fn check_parameters(template: &Template<'_>, block: &AngularBlock<'_>, refusals: &mut Refusals) {
    let is_conditional = matches!(
        block.kind,
        AngularBlockKind::If
            | AngularBlockKind::ElseIf
            | AngularBlockKind::Switch
            | AngularBlockKind::Case
    );
    for (index, parameter) in block.parameters.iter().enumerate() {
        let expression = match &parameter.kind {
            AngularBlockParameterKind::Plain(_) if is_conditional && index == 0 => parameter.span,
            AngularBlockParameterKind::ForOf { expression, .. }
            | AngularBlockParameterKind::When { expression, .. } => *expression,
            AngularBlockParameterKind::Plain(_) if block.kind == AngularBlockKind::Error => {
                let Some(condition) = error_condition(template, parameter.span) else { continue };
                condition
            }
            _ => continue,
        };
        refusals.check_code(template, expression, ExpressionKind::Block);
    }
}

/// The expression of an `@error (when …)`, of which the compiler only reads the first line.
fn error_condition(template: &Template<'_>, parameter: Span) -> Option<Span> {
    let line = parameter.slice(template.source).lines().next()?;
    let condition = line.strip_prefix("when")?;
    let start = parameter.start + 4;
    let end = start + u32::try_from(condition.len()).ok()?;
    condition.starts_with(char::is_whitespace).then_some(Span::new(start, end))
}

/// The blocks that go with the one of `node`, such as the `@else` of an `@if`.
fn connected_blocks<'t, 'a>(
    template: &'t Template<'a>,
    node: &Node<'a>,
) -> Vec<&'t AngularBlock<'a>> {
    let next = |id: &NodeId| template.root[*id].next;
    let siblings = std::iter::successors(node.next, next);
    let siblings = siblings.map(|id| &template.root[id].kind);
    siblings
        .filter(|kind| !matches!(kind, NodeKind::Text(_) | NodeKind::Comment(_)))
        .map_while(|kind| match kind {
            NodeKind::AngularBlock(block) if block.connected => Some(&**block),
            _ => None,
        })
        .collect()
}

/// Whether the `@switch` around `node` checks it.
fn is_in_switch(template: &Template<'_>, node: &Node<'_>) -> bool {
    node.parent.is_some_and(|parent| {
        matches!(
            &template.root[parent].kind,
            NodeKind::AngularBlock(block) if block.kind == AngularBlockKind::Switch
        )
    })
}

fn check_condition(template: &Template<'_>, block: &AngularBlock<'_>, refusals: &mut Refusals) {
    if block.parameters.is_empty() {
        refusals.add(block.open, "Conditional block does not have an expression");
    }
    let mut has_alias = false;
    for parameter in block.parameters.iter().skip(1) {
        let text = parameter.span.slice(template.source);
        if let AngularBlockParameterKind::As { .. } = &parameter.kind {
            if has_alias {
                refusals.add(parameter.span, "Conditional can only have one \"as\" expression");
            }
            has_alias = true;
        } else if text.starts_with("as ") {
            let message = "\"as\" expression must be a valid JavaScript identifier";
            refusals.add(parameter.span, message);
        } else {
            let message = format!("Unrecognized conditional parameter \"{text}\"");
            refusals.add(parameter.span, message);
        }
    }
}

fn check_else(connected: &[&AngularBlock<'_>], refusals: &mut Refusals) {
    let mut has_else = false;
    for (index, block) in connected.iter().enumerate() {
        if block.kind != AngularBlockKind::Else {
            continue;
        }
        if has_else {
            refusals.add(block.open, "Conditional can only have one @else block");
        } else if index + 1 < connected.len() {
            refusals.add(block.open, "@else block must be last inside the conditional");
        } else if !block.parameters.is_empty() {
            refusals.add(block.open, "@else block cannot have parameters");
        }
        has_else = true;
    }
}

fn check_empty(connected: &[&AngularBlock<'_>], refusals: &mut Refusals) {
    let empties = connected.iter().filter(|block| block.kind == AngularBlockKind::Empty);
    for (index, block) in empties.enumerate() {
        if index > 0 {
            refusals.add(block.open, "@for loop can only have one @empty block");
        } else if !block.parameters.is_empty() {
            refusals.add(block.open, "@empty block cannot have parameters");
        }
    }
}

fn check_defer(connected: &[&AngularBlock<'_>], refusals: &mut Refusals) {
    for (kind, name) in [
        (AngularBlockKind::Placeholder, "placeholder"),
        (AngularBlockKind::Loading, "loading"),
        (AngularBlockKind::Error, "error"),
    ] {
        for block in connected.iter().filter(|block| block.kind == kind).skip(1) {
            let message = format!("@defer block can only have one @{name} block");
            refusals.add(block.open, message);
        }
    }
}

fn check_for(template: &Template<'_>, block: &AngularBlock<'_>, refusals: &mut Refusals) {
    let mut parameters = block.parameters.iter();
    let Some(first) = parameters.next() else {
        refusals.add(block.open, "@for loop does not have an expression");
        return;
    };
    let AngularBlockParameterKind::ForOf { item, .. } = &first.kind else {
        refusals.add(
            first.span,
            "Cannot parse expression. @for loop expression must match the pattern \"<identifier> of <expression>\"",
        );
        return;
    };
    let item = item.slice(template.source);
    if FOR_VARIABLES.contains(&item) {
        let variables = FOR_VARIABLES.join(", ");
        let message = format!("@for loop item name cannot be one of {variables}.");
        refusals.add(first.span, message);
    }
    let mut names = Vec::new();
    let mut has_track = false;
    for parameter in parameters {
        match &parameter.kind {
            AngularBlockParameterKind::Let(variables) => {
                for variable in variables {
                    let name = variable.name.slice(template.source);
                    let value = variable.value.slice(template.source);
                    check_let(item, &names, (name, value), parameter.span, refusals);
                    names.push(name);
                }
            }
            AngularBlockParameterKind::Track { expression, .. } => {
                if has_track {
                    let message = "@for loop can only have one \"track\" expression";
                    refusals.add(parameter.span, message);
                } else if is_empty(expression.slice(template.source)) {
                    refusals.add(block.open, "@for loop must have a \"track\" expression");
                } else {
                    check_track(template, *expression, parameter, refusals);
                }
                has_track = true;
            }
            _ => {
                let text = parameter.span.slice(template.source);
                let message = match text.strip_prefix("let ") {
                    Some(variables) => let_problem(variables).to_owned(),
                    None => format!("Unrecognized @for loop parameter \"{text}\""),
                };
                refusals.add(parameter.span, message);
            }
        }
    }
    if !has_track {
        refusals.add(block.open, "@for loop must have a \"track\" expression");
    }
}

/// Why the variables after a `let` could not be read.
fn let_problem(variables: &str) -> &'static str {
    let is_assignment = |variable: &str| {
        let sides = variable.split('=').map(str::trim).collect::<Vec<_>>();
        matches!(sides.as_slice(), [name, value] if !name.is_empty() && !value.is_empty())
    };
    if variables.split(',').all(is_assignment) {
        "\"let\" parameter must be a valid JavaScript identifier"
    } else {
        "Invalid @for loop \"let\" parameter. Parameter should match the pattern \"<name> = <variable name>\""
    }
}

fn check_track(
    template: &Template<'_>,
    expression: Span,
    parameter: &AngularBlockParameter<'_>,
    refusals: &mut Refusals,
) {
    if refusals.check_code(template, expression, ExpressionKind::Block)
        && template.first_code(expression).is_some_and(|code| !code.pipelines.is_empty())
    {
        refusals.add(parameter.span, "Cannot use pipes in track expressions");
    }
}

/// Checks a `let name = value` of a `@for` over `item`, after those of `names`.
fn check_let(
    item: &str,
    names: &[&str],
    (name, value): (&str, &str),
    span: Span,
    refusals: &mut Refusals,
) {
    if !FOR_VARIABLES.contains(&value) {
        let variables = FOR_VARIABLES.join(", ");
        refusals.add(
            span,
            format!(
                "Unknown \"let\" parameter variable \"{value}\". The allowed variables are: {variables}"
            ),
        );
    } else if name == item {
        let message =
            format!("Invalid @for loop \"let\" parameter. Variable cannot be called \"{item}\"");
        refusals.add(span, message);
    } else if FOR_VARIABLES.contains(&name) || names.contains(&name) {
        refusals.add(span, format!("Duplicate \"let\" parameter variable \"{value}\""));
    }
}

fn check_switch(
    template: &Template<'_>,
    id: NodeId,
    switch: &AngularBlock<'_>,
    refusals: &mut Refusals,
) {
    if switch.parameters.len() != 1 {
        refusals.add(switch.open, "@switch block must have exactly one parameter");
        return;
    }
    let mut has_default = false;
    let mut has_never = false;
    for (_, node) in template.root.children(id) {
        let block = match &node.kind {
            NodeKind::Comment(_) => continue,
            NodeKind::Text(_) if is_blank(node.span.slice(template.source)) => continue,
            NodeKind::AngularBlock(block) => block,
            _ => {
                refusals.add(start(node), ONLY_CASES);
                continue;
            }
        };
        let is_never = block.kind == AngularBlockKind::DefaultNever;
        match block.kind {
            AngularBlockKind::Case => {
                if block.parameters.len() != 1 {
                    refusals.add(block.open, "@case block must have exactly one parameter");
                }
            }
            AngularBlockKind::Default | AngularBlockKind::DefaultNever => {
                if has_default {
                    refusals.add(block.open, "@switch block can only have one @default block");
                } else if !is_never && !block.parameters.is_empty() {
                    refusals.add(block.open, "@default block cannot have parameters");
                }
                has_default = true;
            }
            _ => {
                refusals.add(block.open, ONLY_CASES);
                continue;
            }
        }
        if has_never {
            refusals.add(
                block.open,
                "@default block with \"never\" parameter must be the last case in a switch",
            );
        }
        has_never |= is_never;
    }
}

const ONLY_CASES: &str = "@switch block can only contain @case and @default blocks";

fn start(node: &Node<'_>) -> Span {
    match &node.kind {
        NodeKind::Element(element) => element.start_tag,
        NodeKind::Text(text) => text.content,
        _ => node.span,
    }
}

fn is_blank(text: &str) -> bool {
    text.replace("&nbsp;", "").trim().is_empty()
}
