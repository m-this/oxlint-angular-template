use oxc_ast::ast::{
    CallExpression, ChainElement, ComputedMemberExpression, Expression, StaticMemberExpression,
    TSNonNullExpression,
};
use oxlint_angular_template_syntax::Code;

/// The string, when the code is a string literal and nothing else.
pub(super) fn string_value<'a>(code: &Code<'a>) -> Option<&'a str> {
    match code.expression() {
        Expression::StringLiteral(literal) if code.pipelines.is_empty() => literal.value.as_str(),
        _ => None,
    }
}

/// The name a call is made by: `b` of `a.b()` and of `a?.b()`.
pub(super) fn callee_name<'e>(callee: &'e Expression<'_>) -> Option<&'e str> {
    match callee {
        Expression::Identifier(identifier) => Some(identifier.name.as_str()),
        Expression::StaticMemberExpression(member) => Some(member.property.name.as_str()),
        _ => None,
    }
}

pub(super) fn is_number(expression: &Expression<'_>, number: f64) -> bool {
    matches!(expression, Expression::NumericLiteral(literal) if literal.value.total_cmp(&number).is_eq())
}

/// Whether both read the same thing, `this.a` and `a` included. When in doubt, they do not.
///
/// Pipes are not in the expressions: the caller checks that there are none.
pub(super) fn are_equivalent(a: &Expression<'_>, b: &Expression<'_>) -> bool {
    match (Shape::of(a), Shape::of(b)) {
        (Shape::Member(a), Shape::Member(b)) => {
            a.optional == b.optional
                && a.property.name == b.property.name
                && are_equivalent(&a.object, &b.object)
        }
        (Shape::Member(member), Shape::Other(Expression::Identifier(identifier)))
        | (Shape::Other(Expression::Identifier(identifier)), Shape::Member(member)) => {
            matches!(member.object, Expression::ThisExpression(_))
                && !member.optional
                && member.property.name == identifier.name
        }
        (Shape::Index(a), Shape::Index(b)) => {
            a.optional == b.optional
                && are_equivalent(&a.object, &b.object)
                && are_equivalent(&a.expression, &b.expression)
        }
        (Shape::Call(a), Shape::Call(b)) => {
            a.optional == b.optional
                && a.arguments.len() == b.arguments.len()
                && are_equivalent(&a.callee, &b.callee)
                && a.arguments.iter().zip(&b.arguments).all(|(a, b)| {
                    matches!((a.as_expression(), b.as_expression()), (Some(a), Some(b)) if are_equivalent(a, b))
                })
        }
        (Shape::NonNull(a), Shape::NonNull(b)) => are_equivalent(&a.expression, &b.expression),
        (Shape::Other(a), Shape::Other(b)) => are_equivalent_others(a, b),
        _ => false,
    }
}

fn are_equivalent_others(a: &Expression<'_>, b: &Expression<'_>) -> bool {
    match (a, b) {
        (Expression::Identifier(a), Expression::Identifier(b)) => a.name == b.name,
        (Expression::ThisExpression(_), Expression::ThisExpression(_))
        | (Expression::NullLiteral(_), Expression::NullLiteral(_)) => true,
        (Expression::StringLiteral(a), Expression::StringLiteral(b)) => a.value == b.value,
        (Expression::BooleanLiteral(a), Expression::BooleanLiteral(b)) => a.value == b.value,
        (Expression::NumericLiteral(a), b) => is_number(b, a.value),
        (Expression::UnaryExpression(a), Expression::UnaryExpression(b)) => {
            a.operator == b.operator && are_equivalent(&a.argument, &b.argument)
        }
        (Expression::BinaryExpression(a), Expression::BinaryExpression(b)) => {
            a.operator == b.operator
                && are_equivalent(&a.left, &b.left)
                && are_equivalent(&a.right, &b.right)
        }
        (Expression::LogicalExpression(a), Expression::LogicalExpression(b)) => {
            a.operator == b.operator
                && are_equivalent(&a.left, &b.left)
                && are_equivalent(&a.right, &b.right)
        }
        (Expression::ConditionalExpression(a), Expression::ConditionalExpression(b)) => {
            are_equivalent(&a.test, &b.test)
                && are_equivalent(&a.consequent, &b.consequent)
                && are_equivalent(&a.alternate, &b.alternate)
        }
        _ => false,
    }
}

/// An expression without the node around `a?.b`, which `a?.b.c` has around the whole chain.
enum Shape<'e, 'a> {
    Member(&'e StaticMemberExpression<'a>),
    Index(&'e ComputedMemberExpression<'a>),
    Call(&'e CallExpression<'a>),
    NonNull(&'e TSNonNullExpression<'a>),
    Other(&'e Expression<'a>),
}

impl<'e, 'a> Shape<'e, 'a> {
    fn of(expression: &'e Expression<'a>) -> Self {
        match expression {
            Expression::StaticMemberExpression(member) => Self::Member(member),
            Expression::ComputedMemberExpression(member) => Self::Index(member),
            Expression::CallExpression(call) => Self::Call(call),
            Expression::TSNonNullExpression(non_null) => Self::NonNull(non_null),
            Expression::ChainExpression(chain) => match &chain.expression {
                ChainElement::StaticMemberExpression(member) => Self::Member(member),
                ChainElement::ComputedMemberExpression(member) => Self::Index(member),
                ChainElement::CallExpression(call) => Self::Call(call),
                ChainElement::TSNonNullExpression(non_null) => Self::NonNull(non_null),
                ChainElement::PrivateFieldExpression(_) => Self::Other(expression),
            },
            _ => Self::Other(expression),
        }
    }
}
