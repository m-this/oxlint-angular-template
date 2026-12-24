//! The expressions of a template as nodes of angular-eslint's tree.

use oxc_ast::ast::{
    Argument, ArrayExpressionElement, AssignmentTarget, CallExpression, ChainElement,
    ComputedMemberExpression, Expression, ObjectPropertyKind, SpreadElement,
    StaticMemberExpression, TSNonNullExpression, TemplateLiteral, UnaryOperator,
};
use oxc_span::GetSpan;
use oxlint_angular_template_syntax::{Code, Span};

use super::{Builder, TreeId, Value};

impl<'t, 'a> Builder<'_, 't, 'a> {
    /// The code in `within`, a `Chain` when it is several statements.
    pub(super) fn bound(&mut self, within: Span, parent: TreeId) {
        let codes = self.codes(within);
        let start = codes.first().map_or(within.start, |code| code.span.start);
        let end = codes.last().map_or(within.end, |code| code.span.end);
        let span = Span::new(start, end);
        let mut parent = self.push(parent, "ASTWithSource", span);
        if self.context.text(within).trim().is_empty() {
            self.push(parent, "EmptyExpr", span);
        }
        if codes.len() > 1 {
            parent = self.push(parent, "Chain", span);
        }
        self.expressions(within, parent);
    }

    pub(super) fn interpolations(&mut self, whole: Span, expressions: &[Span], parent: TreeId) {
        let parent = self.push(parent, "ASTWithSource", whole);
        let parent = self.push(parent, "Interpolation", whole);
        for within in expressions {
            self.expressions(*within, parent);
        }
    }

    pub(super) fn expressions(&mut self, within: Span, parent: TreeId) {
        for code in self.codes(within) {
            self.expression(code, code.expression(), parent);
        }
    }

    /// The pieces of code in `within`, without the arguments of their pipes.
    fn codes(&self, within: Span) -> Vec<&'t Code<'a>> {
        let codes = &self.template.codes;
        let first = codes.partition_point(|code| code.span.start < within.start);
        let mut outer = Vec::<&Code<'a>>::new();
        for code in codes.get(first..).unwrap_or_default() {
            if code.span.start >= within.end {
                break;
            }
            if outer.last().is_none_or(|last| last.span.end <= code.span.start) {
                outer.push(code);
            }
        }
        outer
    }

    fn push(&mut self, parent: TreeId, kind: &'static str, span: Span) -> TreeId {
        self.tree.push(Some(parent), kind, span, Vec::new())
    }

    fn push_with(
        &mut self,
        parent: TreeId,
        kind: &'static str,
        span: Span,
        value: (&'static str, Value),
    ) -> TreeId {
        self.tree.push(Some(parent), kind, span, vec![value])
    }

    fn expression(&mut self, code: &'t Code<'a>, expression: &Expression<'a>, parent: TreeId) {
        let span = code.source_span(expression.span());
        let Some(pipeline) = code.pipelines.iter().find(|pipeline| pipeline.operand == span) else {
            return self.bare(code, expression, parent);
        };
        let mut inner = parent;
        let mut pipes = Vec::with_capacity(pipeline.pipes.len());
        for pipe in pipeline.pipes.iter().rev() {
            let span = Span::new(span.start, pipe.span.end);
            let name = Value::Text(pipe.name.clone());
            inner = self.push_with(inner, "BindingPipe", span, ("name", name));
            pipes.push((inner, pipe.span));
        }
        self.bare(code, expression, inner);
        for (id, pipe) in pipes.into_iter().rev() {
            self.expressions(pipe, id);
        }
    }

    /// An expression without the pipes that apply to it.
    fn bare(&mut self, code: &'t Code<'a>, expression: &Expression<'a>, parent: TreeId) {
        let span = code.source_span(expression.span());
        let literal = |value| ("value", value);
        match expression {
            Expression::Identifier(it) if it.name == "undefined" => {
                self.push(parent, "LiteralPrimitive", span);
            }
            Expression::Identifier(_) => self.variable(span, parent),
            // Not in the source: it makes `this.delete` of a name TypeScript reserves
            Expression::ThisExpression(_) if span.is_empty() => {
                self.push(parent, "ImplicitReceiver", span);
            }
            Expression::ThisExpression(_) => {
                self.push(parent, "ThisReceiver", span);
            }
            Expression::NullLiteral(_) => {
                self.push_with(parent, "LiteralPrimitive", span, literal(Value::Null));
            }
            Expression::BooleanLiteral(it) => {
                let value = literal(Value::Boolean(it.value));
                self.push_with(parent, "LiteralPrimitive", span, value);
            }
            Expression::NumericLiteral(it) => {
                let value = literal(Value::Number(it.value));
                self.push_with(parent, "LiteralPrimitive", span, value);
            }
            Expression::StringLiteral(it) => {
                let value = literal(Value::Text(it.value.display().to_string()));
                self.push_with(parent, "LiteralPrimitive", span, value);
            }
            Expression::RegExpLiteral(_) => {
                self.push(parent, "RegularExpressionLiteral", span);
            }
            Expression::TemplateLiteral(it) => self.template_literal(code, it, parent),
            Expression::TaggedTemplateExpression(it) => {
                let id = self.push(parent, "TaggedTemplateLiteral", span);
                self.expression(code, &it.tag, id);
                self.template_literal(code, &it.quasi, id);
            }
            Expression::ArrayExpression(it) => {
                let id = self.push(parent, "LiteralArray", span);
                for element in &it.elements {
                    match element {
                        ArrayExpressionElement::SpreadElement(it) => self.spread(code, it, id),
                        element => {
                            if let Some(expression) = element.as_expression() {
                                self.expression(code, expression, id);
                            }
                        }
                    }
                }
            }
            Expression::ObjectExpression(it) => {
                let id = self.push(parent, "LiteralMap", span);
                for property in &it.properties {
                    self.property(code, property, id);
                }
            }
            Expression::ArrowFunctionExpression(it) => {
                let id = self.push(parent, "ArrowFunction", span);
                if let Some(body) = it.body.as_expression() {
                    self.expression(code, body, id);
                }
            }
            Expression::ParenthesizedExpression(it) => {
                // Some are added for TypeScript to read what is inside
                if self.context.text(span).starts_with('(') {
                    let id = self.push(parent, "ParenthesizedExpression", span);
                    self.expression(code, &it.expression, id);
                } else {
                    self.bare(code, &it.expression, parent);
                }
            }
            expression => self.operation(code, expression, parent),
        }
    }

    /// An operator, a call or a read, with its operands.
    fn operation(&mut self, code: &'t Code<'a>, expression: &Expression<'a>, parent: TreeId) {
        let span = code.source_span(expression.span());
        let operation = |operator: &str| ("operation", Value::Text(operator.to_owned()));
        match expression {
            Expression::StaticMemberExpression(it) => self.read(code, it, parent),
            Expression::ComputedMemberExpression(it) => self.keyed_read(code, it, parent),
            Expression::CallExpression(it) => self.call(code, it, parent),
            Expression::TSNonNullExpression(it) => self.non_null(code, it, parent),
            Expression::ChainExpression(it) => match &it.expression {
                ChainElement::StaticMemberExpression(it) => self.read(code, it, parent),
                ChainElement::ComputedMemberExpression(it) => self.keyed_read(code, it, parent),
                ChainElement::CallExpression(it) => self.call(code, it, parent),
                ChainElement::TSNonNullExpression(it) => self.non_null(code, it, parent),
                ChainElement::PrivateFieldExpression(_) => {}
            },
            Expression::BinaryExpression(it) => {
                let operator = operation(it.operator.as_str());
                let id = self.push_with(parent, "Binary", span, operator);
                self.expression(code, &it.left, id);
                self.expression(code, &it.right, id);
            }
            Expression::LogicalExpression(it) => {
                let operator = operation(it.operator.as_str());
                let id = self.push_with(parent, "Binary", span, operator);
                self.expression(code, &it.left, id);
                self.expression(code, &it.right, id);
            }
            Expression::AssignmentExpression(it) => {
                let operator = operation(it.operator.as_str());
                let id = self.push_with(parent, "Binary", span, operator);
                match &it.left {
                    AssignmentTarget::AssignmentTargetIdentifier(it) => {
                        self.variable(code.source_span(it.span), id);
                    }
                    AssignmentTarget::StaticMemberExpression(it) => self.read(code, it, id),
                    AssignmentTarget::ComputedMemberExpression(it) => self.keyed_read(code, it, id),
                    _ => {}
                }
                self.expression(code, &it.right, id);
            }
            Expression::ConditionalExpression(it) => {
                let id = self.push(parent, "Conditional", span);
                self.expression(code, &it.test, id);
                self.expression(code, &it.consequent, id);
                self.expression(code, &it.alternate, id);
            }
            Expression::UnaryExpression(it) => {
                let id = match it.operator {
                    UnaryOperator::LogicalNot => self.push(parent, "PrefixNot", span),
                    UnaryOperator::Typeof => self.push(parent, "TypeofExpression", span),
                    UnaryOperator::Void => self.push(parent, "VoidExpression", span),
                    operator => {
                        let value = Value::Text(operator.as_str().to_owned());
                        self.push_with(parent, "Unary", span, ("operator", value))
                    }
                };
                self.expression(code, &it.argument, id);
            }
            _ => {}
        }
    }

    /// A property of the component or a variable of the template.
    fn variable(&mut self, span: Span, parent: TreeId) {
        let name = Value::Text(self.context.text(span).to_owned());
        let id = self.push_with(parent, "PropertyRead", span, ("name", name));
        self.push(id, "ImplicitReceiver", Span::empty(span.start));
    }

    fn read(&mut self, code: &'t Code<'a>, member: &StaticMemberExpression<'a>, parent: TreeId) {
        let kind = if member.optional { "SafePropertyRead" } else { "PropertyRead" };
        let name = self.context.text(code.source_span(member.property.span)).to_owned();
        let span = code.source_span(member.span);
        let id = self.push_with(parent, kind, span, ("name", Value::Text(name)));
        self.expression(code, &member.object, id);
    }

    fn keyed_read(
        &mut self,
        code: &'t Code<'a>,
        member: &ComputedMemberExpression<'a>,
        parent: TreeId,
    ) {
        let kind = if member.optional { "SafeKeyedRead" } else { "KeyedRead" };
        let id = self.push(parent, kind, code.source_span(member.span));
        self.expression(code, &member.object, id);
        self.expression(code, &member.expression, id);
    }

    fn call(&mut self, code: &'t Code<'a>, call: &CallExpression<'a>, parent: TreeId) {
        let kind = if call.optional { "SafeCall" } else { "Call" };
        let id = self.push(parent, kind, code.source_span(call.span));
        self.expression(code, &call.callee, id);
        for argument in &call.arguments {
            match argument {
                Argument::SpreadElement(it) => self.spread(code, it, id),
                argument => {
                    if let Some(expression) = argument.as_expression() {
                        self.expression(code, expression, id);
                    }
                }
            }
        }
    }

    fn non_null(&mut self, code: &'t Code<'a>, it: &TSNonNullExpression<'a>, parent: TreeId) {
        let id = self.push(parent, "NonNullAssert", code.source_span(it.span));
        self.expression(code, &it.expression, id);
    }

    fn spread(&mut self, code: &'t Code<'a>, it: &SpreadElement<'a>, parent: TreeId) {
        let id = self.push(parent, "SpreadElement", code.source_span(it.span));
        self.expression(code, &it.argument, id);
    }

    fn property(&mut self, code: &'t Code<'a>, property: &ObjectPropertyKind<'a>, parent: TreeId) {
        match property {
            ObjectPropertyKind::ObjectProperty(it) => {
                let key = it.key.static_name().map(|key| key.display().to_string());
                let span = code.source_span(it.key.span());
                self.push_with(
                    parent,
                    "Object",
                    span,
                    ("key", Value::Text(key.unwrap_or_default())),
                );
                self.expression(code, &it.value, parent);
            }
            // Angular has none
            ObjectPropertyKind::MethodProperty(_) => {}
            ObjectPropertyKind::SpreadProperty(it) => {
                self.push(parent, "Object", code.source_span(it.span));
                self.expression(code, &it.argument, parent);
            }
        }
    }

    fn template_literal(
        &mut self,
        code: &'t Code<'a>,
        literal: &TemplateLiteral<'a>,
        parent: TreeId,
    ) {
        let id = self.push(parent, "TemplateLiteral", code.source_span(literal.span));
        for text in &literal.quasis {
            self.push(id, "TemplateLiteralElement", code.source_span(text.span));
        }
        for expression in &literal.expressions {
            self.expression(code, expression, id);
        }
    }
}
