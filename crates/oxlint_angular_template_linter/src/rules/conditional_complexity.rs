use oxc_ast::ast::{Expression, UnaryOperator};
use oxc_span::GetSpan;
use oxlint_angular_template_syntax::{
    Code, Span,
    ast::{
        AngularAttribute, AngularBlockKind, AngularTemplateBinding, Attribute, AttributeKind,
        Interpolation, NodeKind,
    },
};

use super::{Options, known_options, limit};
use crate::{Context, Rule};

/// How many operators and conditionals an expression has.
#[derive(Debug)]
pub(crate) struct ConditionalComplexity {
    complexity_max: u32,
}

impl ConditionalComplexity {
    pub(crate) fn new(options: &Options) -> Result<Self, String> {
        const OPTION: &str = "maxComplexity";
        known_options(options, &[OPTION])?;
        Ok(Self { complexity_max: limit(options, OPTION, 5)? })
    }
}

impl Rule for ConditionalComplexity {
    fn check_template(&self, context: &mut Context<'_, '_>) {
        for node in &context.template.root.nodes {
            match &node.kind {
                NodeKind::Interpolation(_) => {
                    self.check(Interpolation::expression(node.span), false, context);
                }
                NodeKind::AngularLetDeclaration(declaration) => {
                    self.check(declaration.value, true, context);
                }
                NodeKind::AngularBlock(block) => {
                    let is_condition = matches!(
                        block.kind,
                        AngularBlockKind::If | AngularBlockKind::ElseIf | AngularBlockKind::Switch
                    );
                    for (index, parameter) in block.parameters.iter().enumerate() {
                        let is_error = block.kind == AngularBlockKind::Error
                            && context.text(parameter.span).starts_with("when");
                        if is_error || (is_condition && index == 0) {
                            self.check(parameter.span, true, context);
                        }
                    }
                }
                NodeKind::Element(element) => {
                    for attribute in &element.attributes {
                        self.check_attribute(attribute, context);
                    }
                }
                _ => {}
            }
        }
    }
}

impl ConditionalComplexity {
    fn check_attribute(&self, attribute: &Attribute<'_>, context: &mut Context<'_, '_>) {
        let AttributeKind::Angular(kind) = &attribute.kind else { return };
        match kind {
            AngularAttribute::Property(..) | AngularAttribute::TwoWay(..) => {
                if let Some(value) = attribute.value {
                    self.check(value.span, true, context);
                }
            }
            AngularAttribute::Template(Some(bindings)) => {
                for binding in bindings.iter() {
                    if let AngularTemplateBinding::Expression { expression: Some(span), .. } =
                        binding
                    {
                        self.check(*span, true, context);
                    }
                }
            }
            AngularAttribute::Interpolation(interpolations) => {
                for interpolation in interpolations.iter() {
                    self.check(interpolation.expression, false, context);
                }
            }
            _ => {}
        }
    }

    /// Checks the code in `within`. angular-eslint takes the pipe off a `{{ }}` once, and twice off
    /// the other bindings: `(a && b | p) | q` counts there only.
    fn check(&self, within: Span, is_binding: bool, context: &mut Context<'_, '_>) {
        let Some(code) = context.template.first_code(within) else { return };
        let root = Piped::new(code, code.expression());
        let root = if is_binding { root.unwrapped(code) } else { root };
        let total = root.complexity(code);
        let limit = self.complexity_max;
        if total > limit {
            context.report(
                code.span,
                format!("The conditional complexity {total} exceeds the defined limit {limit}"),
                "Give the condition a name in the component",
            );
        }
    }
}

/// An expression and how many pipes apply to it.
#[derive(Clone, Copy)]
struct Piped<'e, 'a> {
    expression: &'e Expression<'a>,
    pipes: usize,
}

impl<'e, 'a> Piped<'e, 'a> {
    fn new(code: &Code<'a>, expression: &'e Expression<'a>) -> Self {
        let span = code.source_span(expression.span());
        let pipeline = code.pipelines.iter().find(|pipeline| pipeline.operand == span);
        Self { expression, pipes: pipeline.map_or(0, |pipeline| pipeline.pipes.len()) }
    }

    fn without_parentheses(self, code: &Code<'a>) -> Self {
        match self.expression {
            Expression::ParenthesizedExpression(parentheses) if self.pipes == 0 => {
                Self::new(code, &parentheses.expression)
            }
            _ => self,
        }
    }

    /// Without its parentheses, then without its last pipe.
    fn unwrapped(self, code: &Code<'a>) -> Self {
        let inner = self.without_parentheses(code);
        Self { pipes: inner.pipes.saturating_sub(1), ..inner }
    }

    fn operands(self) -> Option<Operands<'e, 'a>> {
        if self.pipes > 0 {
            return None;
        }
        match self.expression {
            Expression::BinaryExpression(it) => Some(Operands::Two(&it.left, &it.right)),
            Expression::LogicalExpression(it) => Some(Operands::Two(&it.left, &it.right)),
            // Angular reads `-a` as `0 - a`
            Expression::UnaryExpression(it)
                if matches!(
                    it.operator,
                    UnaryOperator::UnaryNegation | UnaryOperator::UnaryPlus
                ) =>
            {
                Some(Operands::One(&it.argument))
            }
            Expression::ConditionalExpression(it) => {
                Some(Operands::Three([&it.test, &it.consequent, &it.alternate]))
            }
            _ => None,
        }
    }

    fn complexity(self, code: &Code<'a>) -> u32 {
        let of = |expression| Self::new(code, expression);
        // angular-eslint does not look under the pipe of an operand
        let of_operand = |expression| {
            let operand = of(expression);
            operand.without_parentheses(code).operands().map_or(0, |_| operand.complexity(code))
        };
        match self.unwrapped(code).operands() {
            None => 0,
            Some(Operands::One(operand)) => 1 + of_operand(operand),
            Some(Operands::Two(left, right)) => 1 + of_operand(left) + of_operand(right),
            Some(Operands::Three(parts)) => {
                1 + parts.into_iter().map(|part| of(part).complexity(code)).sum::<u32>()
            }
        }
    }
}

enum Operands<'e, 'a> {
    One(&'e Expression<'a>),
    Two(&'e Expression<'a>, &'e Expression<'a>),
    Three([&'e Expression<'a>; 3]),
}

#[cfg(test)]
#[path = "conditional_complexity_tests.rs"]
mod tests;
