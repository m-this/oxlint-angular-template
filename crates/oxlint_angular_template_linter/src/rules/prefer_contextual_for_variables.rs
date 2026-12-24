use std::collections::HashMap;

use oxc_ast::ast::{
    BinaryExpression, BinaryOperator, ConditionalExpression, Expression, LogicalExpression,
    LogicalOperator, StaticMemberExpression, UnaryExpression, UnaryOperator,
};
use oxc_ast_visit::{Visit, walk};
use oxc_span::GetSpan;
use oxlint_angular_template_syntax::{
    Code, Span, Template,
    ast::{AngularBlockKind, AngularBlockParameterKind, AngularLetVariable, NodeId, NodeKind},
};
use serde_json::Value;

use super::{
    Options,
    expressions::{are_equivalent, is_number},
    known_options, names,
};
use crate::{Context, Fix, Rule};

mod alias_fix;

const VARIABLES: [&str; 6] = ["$count", "$index", "$first", "$last", "$even", "$odd"];

/// Aliases and computations of what `@for` gives: `let i = $index`, `$index === 0`.
#[derive(Debug)]
pub(crate) struct PreferContextualForVariables {
    /// By variable.
    allowed_aliases: HashMap<String, Vec<String>>,
}

impl PreferContextualForVariables {
    pub(crate) fn new(options: &Options) -> Result<Self, String> {
        const OPTION: &str = "allowedAliases";
        known_options(options, &[OPTION])?;
        let aliases = match options.get(OPTION) {
            None => return Ok(Self { allowed_aliases: HashMap::new() }),
            Some(Value::Object(aliases)) => aliases,
            Some(_) => return Err(format!("\"{OPTION}\" must be an object")),
        };
        known_options(aliases, &VARIABLES)?;
        let allowed_aliases =
            aliases.keys().map(|variable| Ok((variable.clone(), names(aliases, variable)?)));
        Ok(Self { allowed_aliases: allowed_aliases.collect::<Result<_, String>>()? })
    }

    fn allows(&self, alias: &str, variable: &str) -> bool {
        self.allowed_aliases.get(variable).is_some_and(|names| names.iter().any(|it| it == alias))
    }

    fn check_aliases(&self, loops: &[ForLoop<'_, '_>], context: &mut Context<'_, '_>) {
        for each in loops.iter().filter(|each| !each.is_nested && !each.has_nested) {
            for (index, alias) in each.aliases.iter().enumerate() {
                let variable = context.text(alias.value);
                if VARIABLES.contains(&variable) && !self.allows(context.text(alias.name), variable)
                {
                    let fix = alias_fix::remove(context, each, index);
                    context.report_fix(
                        Span::new(alias.name.start, alias.value.end),
                        format!("Use the '{variable}' contextual variable instead of aliasing it."),
                        "Only nested `@for` blocks need an alias, to read the variable of the outer one",
                        fix,
                    );
                }
            }
        }
    }
}

impl Rule for PreferContextualForVariables {
    fn check_template(&self, context: &mut Context<'_, '_>) {
        let template = context.template;
        let loops = for_loops(template);
        self.check_aliases(&loops, context);

        let conditions = if_conditions(template);
        let mut following = loops.iter().peekable();
        let mut open = Vec::new();
        for code in &template.codes {
            while let Some(each) = following.next_if(|it| it.span.start <= code.span.start) {
                open.push(each);
            }
            while open.pop_if(|it| it.span.end <= code.span.start).is_some() {}
            let Some(innermost) = open.last() else { continue };
            let in_body =
                innermost.body.start <= code.span.start && code.span.end <= innermost.body.end;
            let mut visitor = Visitor { source: innermost.source, code, context, in_body };
            if conditions.binary_search(&code.span.start).is_ok() {
                visitor.check_truthy(code.expression());
            }
            visitor.visit_expression(code.expression());
        }
    }
}

pub(super) struct ForLoop<'t, 'a> {
    /// With its `@empty`.
    span: Span,
    /// Between its braces, the only place where its variables exist.
    body: Span,
    /// What it goes through, when it has no pipes.
    source: Option<&'t Expression<'a>>,
    aliases: Vec<AngularLetVariable>,
    is_nested: bool,
    has_nested: bool,
}

/// The `@for` blocks by their start, so that a loop comes before the ones in it.
fn for_loops<'t, 'a>(template: &'t Template<'a>) -> Vec<ForLoop<'t, 'a>> {
    let mut loops = Vec::<ForLoop<'t, 'a>>::new();
    let mut end_max = 0;
    for (id, block) in template.blocks().filter(|(_, block)| block.kind == AngularBlockKind::For) {
        let span = Span::new(block.open.start, connected_end(template, id));
        let is_nested = span.start < end_max;
        // A loop that holds others is followed by the first of them
        if let Some(previous) = loops.last_mut() {
            previous.has_nested = span.start < previous.span.end;
        }
        end_max = end_max.max(span.end);
        let close = block.close.map_or(block.open.end, |close| close.start);
        let mut each = ForLoop {
            span,
            body: Span::new(block.open.end, close),
            source: None,
            aliases: Vec::new(),
            is_nested,
            has_nested: false,
        };
        for parameter in &block.parameters {
            match &parameter.kind {
                AngularBlockParameterKind::ForOf { expression, .. } => {
                    let code = template.first_code(*expression);
                    let code = code.filter(|code| code.pipelines.is_empty());
                    each.source = code.map(Code::expression);
                }
                AngularBlockParameterKind::Let(variables) => {
                    each.aliases.extend(variables.iter().copied());
                }
                _ => {}
            }
        }
        loops.push(each);
    }
    loops
}

/// Where the last block connected to the one at `id` ends.
fn connected_end(template: &Template<'_>, id: NodeId) -> u32 {
    let root = &template.root;
    let following = std::iter::successors(root[id].next, |&next| root[next].next);
    let mut end = root[id].span.end;
    for next in following.map(|next| &root[next]) {
        match &next.kind {
            NodeKind::AngularBlock(block) if block.connected => end = next.span.end,
            NodeKind::AngularBlock(_) | NodeKind::Element(_) => break,
            _ => {}
        }
    }
    end
}

/// Where the conditions of `@if` and `@else if` start, in order.
fn if_conditions(template: &Template<'_>) -> Vec<u32> {
    let ifs = template
        .blocks()
        .filter(|(_, block)| matches!(block.kind, AngularBlockKind::If | AngularBlockKind::ElseIf));
    ifs.filter_map(|(_, block)| Some(block.parameters.first()?.span.start)).collect()
}

/// The variable that replaces an expression.
#[derive(Clone, Copy)]
struct Replacement {
    variable: &'static str,
    help: &'static str,
    /// What to write.
    code: &'static str,
}

const COUNT: Replacement =
    Replacement { variable: "$count", help: "Write `$count`", code: "$count" };
const FIRST: Replacement =
    Replacement { variable: "$first", help: "Write `$first`", code: "$first" };
const NOT_FIRST: Replacement =
    Replacement { variable: "$first", help: "Write `!$first`", code: "!$first" };
const LAST: Replacement = Replacement { variable: "$last", help: "Write `$last`", code: "$last" };
const NOT_LAST: Replacement =
    Replacement { variable: "$last", help: "Write `!$last`", code: "!$last" };
const EVEN: Replacement = Replacement { variable: "$even", help: "Write `$even`", code: "$even" };
const ODD: Replacement = Replacement { variable: "$odd", help: "Write `$odd`", code: "$odd" };

/// The sides of the comparisons that a variable replaces.
#[derive(Clone, Copy)]
enum Term {
    Zero,
    One,
    Index,
    Count,
    IndexPlusOne,
    CountMinusOne,
    IndexModuloTwo,
}

/// Checks the code of a loop, but for the loops in it.
struct Visitor<'v, 't, 'a> {
    source: Option<&'v Expression<'a>>,
    code: &'v Code<'a>,
    context: &'v mut Context<'t, 'a>,
    in_body: bool,
}

impl<'a> Visitor<'_, '_, 'a> {
    fn report(&mut self, expression: oxc_span::Span, replacement: Replacement) {
        let span = self.code.source_span(expression);
        let text = self.context.text(span);
        let message = format!("Use '{}' instead of '{text}'.", replacement.variable);
        let fix = self.in_body.then(|| Fix::replace(span, replacement.code));
        self.context.report_fix(span, message, replacement.help, fix);
    }

    /// `$index % 2` is a number: only where its truth alone counts is it `$odd`.
    fn check_truthy(&mut self, expression: &Expression<'a>) {
        if matches!(self.term(expression), Some(Term::IndexModuloTwo)) {
            self.report(expression.span(), ODD);
        }
    }

    fn term(&self, expression: &Expression<'a>) -> Option<Term> {
        if self.code.has_pipe_in(expression.span()) {
            return None;
        }
        match expression {
            _ if is_number(expression, 0.0) => Some(Term::Zero),
            _ if is_number(expression, 1.0) => Some(Term::One),
            _ if is_variable(expression, "$index") => Some(Term::Index),
            _ if is_variable(expression, "$count") => Some(Term::Count),
            _ => computed_term(expression.without_parentheses()),
        }
    }
}

fn is_variable(expression: &Expression<'_>, name: &str) -> bool {
    matches!(expression, Expression::Identifier(identifier) if identifier.name == name)
}

fn computed_term(expression: &Expression<'_>) -> Option<Term> {
    let Expression::BinaryExpression(binary) = expression else { return None };
    let (left, right) = (&binary.left, &binary.right);
    match binary.operator {
        BinaryOperator::Addition
            if (is_variable(left, "$index") && is_number(right, 1.0))
                || (is_number(left, 1.0) && is_variable(right, "$index")) =>
        {
            Some(Term::IndexPlusOne)
        }
        BinaryOperator::Subtraction if is_variable(left, "$count") && is_number(right, 1.0) => {
            Some(Term::CountMinusOne)
        }
        BinaryOperator::Remainder if is_variable(left, "$index") && is_number(right, 2.0) => {
            Some(Term::IndexModuloTwo)
        }
        _ => None,
    }
}

fn replacement(left: Term, operator: BinaryOperator, right: Term) -> Option<Replacement> {
    use BinaryOperator::{GreaterThan, LessThan};
    // Whether equal, then the replacements of `===` and `!==`, and the inequality that means `!==`
    let (equal, different, inequality) = match (left, right) {
        (Term::Index, Term::Zero) => (FIRST, NOT_FIRST, GreaterThan),
        (Term::Index, Term::CountMinusOne) | (Term::IndexPlusOne, Term::Count) => {
            (LAST, NOT_LAST, LessThan)
        }
        (Term::IndexModuloTwo, Term::Zero) => (EVEN, ODD, GreaterThan),
        (Term::IndexModuloTwo, Term::One) => (ODD, EVEN, LessThan),
        _ => return None,
    };
    match operator {
        BinaryOperator::Equality | BinaryOperator::StrictEquality => Some(equal),
        BinaryOperator::Inequality | BinaryOperator::StrictInequality => Some(different),
        _ => (operator == inequality).then_some(different),
    }
}

/// The operator for the same comparison with its sides swapped.
fn swapped(operator: BinaryOperator) -> BinaryOperator {
    match operator {
        BinaryOperator::LessThan => BinaryOperator::GreaterThan,
        BinaryOperator::GreaterThan => BinaryOperator::LessThan,
        other => other,
    }
}

impl<'a> Visit<'a> for Visitor<'_, '_, 'a> {
    fn visit_static_member_expression(&mut self, member: &StaticMemberExpression<'a>) {
        if member.property.name == "length"
            && !member.optional
            && !self.code.has_pipe_in(member.object.span())
            && self.source.is_some_and(|source| are_equivalent(&member.object, source))
        {
            self.report(member.span, COUNT);
        }
        walk::walk_static_member_expression(self, member);
    }

    fn visit_binary_expression(&mut self, binary: &BinaryExpression<'a>) {
        if let (Some(left), Some(right)) = (self.term(&binary.left), self.term(&binary.right))
            && let Some(replacement) = replacement(left, binary.operator, right)
                .or_else(|| replacement(right, swapped(binary.operator), left))
        {
            self.report(binary.span, replacement);
        }
        walk::walk_binary_expression(self, binary);
    }

    fn visit_logical_expression(&mut self, logical: &LogicalExpression<'a>) {
        if logical.operator != LogicalOperator::Coalesce {
            self.check_truthy(&logical.left);
            self.check_truthy(&logical.right);
        }
        walk::walk_logical_expression(self, logical);
    }

    fn visit_unary_expression(&mut self, unary: &UnaryExpression<'a>) {
        if unary.operator == UnaryOperator::LogicalNot {
            let argument = &unary.argument;
            if is_variable(argument, "$odd")
                || matches!(self.term(argument), Some(Term::IndexModuloTwo))
            {
                self.report(unary.span, EVEN);
            } else if is_variable(argument, "$even") {
                self.report(unary.span, ODD);
            }
        }
        walk::walk_unary_expression(self, unary);
    }

    fn visit_conditional_expression(&mut self, conditional: &ConditionalExpression<'a>) {
        self.check_truthy(&conditional.test);
        walk::walk_conditional_expression(self, conditional);
    }
}
