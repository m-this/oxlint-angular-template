use oxc_ast::ast::{Expression, UnaryExpression, UnaryOperator};
use oxc_ast_visit::{Visit, walk};
use oxc_span::GetSpan;
use oxlint_angular_template_syntax::{Code, Pipeline, Span};

use crate::{Context, Edit, Fix, Rule, Suggestion};

/// `!(a | async)` and `!a | async`: `async` gives `null` until the first value.
#[derive(Debug)]
pub(crate) struct NoNegatedAsync;

impl Rule for NoNegatedAsync {
    fn is_local(&self) -> bool {
        true
    }

    fn check_code<'a>(&self, code: &Code<'a>, context: &mut Context<'_, 'a>) {
        if code.pipelines.iter().all(|pipeline| pipeline.pipes.iter().all(|it| it.name != "async"))
        {
            return;
        }
        let mut finder = NegationFinder { negations: Vec::new() };
        finder.visit_expression(code.expression());
        for negation in finder.negations {
            let whole = code.source_span(negation.whole);
            let operand = code.source_span(negation.operand);
            for pipeline in &code.pipelines {
                if !negation.is_negated_again && is_async_result(pipeline, operand) {
                    context.report_suggestions(
                        whole,
                        "Async pipe results should not be negated. Use `(observable | async) === false`, `(observable | async) === null`, or `(observable | async) === undefined` to check its value instead",
                        "The async pipe gives `null` until the first value, which `!` turns into `true`",
                        comparisons(context, whole),
                    );
                }
                if pipeline.operand == whole
                    && let Some(first) = pipeline.pipes.first()
                    && first.name == "async"
                {
                    let suggestions = negation_sign(context, whole).map(|sign| Suggestion {
                        message: "Use non-negated value",
                        fix: Fix::replace(sign, ""),
                    });
                    context.report_suggestions(
                        Span::new(whole.start, first.span.end),
                        "Values used with the async pipe should not be negated.",
                        "`!` applies before the pipe: it negates the observable, not its value",
                        suggestions.into_iter().collect(),
                    );
                }
            }
        }
    }
}

/// The `!` of the negation at `whole`.
fn negation_sign(context: &Context<'_, '_>, whole: Span) -> Option<Span> {
    context.text(whole).starts_with('!').then(|| Span::new(whole.start, whole.start + 1))
}

/// `!a` rewritten as each of the values `a` can be compared with.
fn comparisons(context: &Context<'_, '_>, whole: Span) -> Vec<Suggestion> {
    let Some(sign) = negation_sign(context, whole) else { return Vec::new() };
    let end = Span::new(whole.end, whole.end);
    [
        ("Compare with `false`", " === false"),
        ("Compare with `null`", " === null"),
        ("Compare with `undefined`", " === undefined"),
    ]
    .into_iter()
    .map(|(message, comparison)| Suggestion {
        message,
        fix: Fix(vec![Edit::new(sign, ""), Edit::new(end, comparison)]),
    })
    .collect()
}

/// `operand` is `(… | async)`.
fn is_async_result(pipeline: &Pipeline, operand: Span) -> bool {
    pipeline.parentheses == Some(operand)
        && pipeline.pipes.last().is_some_and(|pipe| pipe.name == "async")
}

struct Negation {
    whole: oxc_span::Span,
    operand: oxc_span::Span,
    /// `!!a`, a conversion to a boolean.
    is_negated_again: bool,
}

struct NegationFinder {
    negations: Vec<Negation>,
}

impl<'a> Visit<'a> for NegationFinder {
    fn visit_unary_expression(&mut self, unary: &UnaryExpression<'a>) {
        let mut unary = unary;
        let mut is_negated_again = false;
        while unary.operator == UnaryOperator::LogicalNot {
            self.negations.push(Negation {
                whole: unary.span,
                operand: unary.argument.span(),
                is_negated_again,
            });
            let Expression::UnaryExpression(inner) = &unary.argument else { break };
            is_negated_again = true;
            unary = inner;
        }
        walk::walk_unary_expression(self, unary);
    }
}
