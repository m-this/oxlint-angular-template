use std::collections::HashSet;

use oxc_ast::ast::{
    ArrayExpressionElement, CallExpression, ChainElement, Expression, ObjectPropertyKind,
    PropertyKey, TemplateLiteral, UnaryOperator,
};
use oxc_ast_visit::{Visit, walk};
use oxc_span::GetSpan;
use oxlint_angular_template_syntax::{Code, Pipe, Pipeline, Span, Template};

use super::views::{Site, ViewId, Views};
use crate::{Context, Rule};

/// `a | async` twice in a view, which subscribes twice.
#[derive(Debug)]
pub(crate) struct PreferLetForAsyncPipe;

impl Rule for PreferLetForAsyncPipe {
    fn check_template(&self, context: &mut Context<'_, '_>) {
        let template = context.template;
        let is_async = |code: &Code<'_>| {
            code.pipelines.iter().flat_map(|it| &it.pipes).any(|pipe| pipe.name == "async")
        };
        if !template.codes.iter().any(is_async) {
            return;
        }
        let views = Views::new(template);
        let mut subscriptions = Vec::new();
        for code in template.codes.iter().filter(|code| is_async(code)) {
            let after = views.sites.partition_point(|site| site.span.start <= code.span.start);
            let site = after.checked_sub(1).and_then(|index| views.sites.get(index));
            let Some(&site) = site.filter(|site| code.span.end <= site.span.end) else { continue };
            let mut finder = Finder { template, views: &views, code, site, found: Vec::new() };
            finder.visit_expression(code.expression());
            subscriptions.append(&mut finder.found);
        }
        subscriptions.sort_by_key(|subscription| subscription.span.start);
        let mut seen = HashSet::new();
        for Subscription { span, view, scope, text } in subscriptions {
            if !seen.insert((view, scope, text)) {
                context.report(
                    span,
                    "The same async pipe expression is used more than once in this template view. Assign its result to an `@let` variable and reuse it.",
                    "Each `async` pipe subscribes on its own",
                );
            }
        }
    }
}

struct Subscription {
    span: Span,
    view: ViewId,
    /// The view its names are looked up in.
    scope: ViewId,
    /// The same for expressions that read the same thing.
    text: String,
}

/// Finds the `async` pipes of a piece of code.
struct Finder<'v, 'a> {
    template: &'v Template<'a>,
    views: &'v Views<'a>,
    code: &'v Code<'a>,
    site: Site,
    found: Vec<Subscription>,
}

impl<'a> Finder<'_, 'a> {
    fn find(&mut self, operand: &Expression<'a>, pipeline: &Pipeline) {
        for (index, pipe) in pipeline.pipes.iter().enumerate() {
            if pipe.name != "async" {
                continue;
            }
            let pipes = pipeline.pipes.get(..=index).unwrap_or_default();
            let Some((scope, text)) = self.normalize(operand, pipes) else { continue };
            let span = Span::new(pipeline.operand.start, pipe.span.end);
            self.found.push(Subscription { span, view: self.site.view, scope, text });
        }
    }

    fn normalize(&self, operand: &Expression<'a>, pipes: &[Pipe]) -> Option<(ViewId, String)> {
        let normalize = |scope| {
            let mut writer = Writer {
                template: self.template,
                views: self.views,
                scope,
                text: String::new(),
                reads_scope: false,
            };
            writer.piped(operand, self.code, pipes)?;
            Some(writer)
        };
        if let Some(scope) = self.site.error_view {
            let writer = normalize(scope)?;
            if writer.reads_scope {
                return Some((scope, writer.text));
            }
        }
        Some((self.site.view, normalize(self.site.view)?.text))
    }
}

impl<'a> Visit<'a> for Finder<'_, 'a> {
    fn visit_expression(&mut self, expression: &Expression<'a>) {
        let code = self.code;
        if let Some(pipeline) = pipeline_of(expression, code) {
            self.find(expression, pipeline);
        }
        walk::walk_expression(self, expression);
    }
}

fn pipeline_of<'c>(expression: &Expression<'_>, code: &'c Code<'_>) -> Option<&'c Pipeline> {
    let span = code.source_span(expression.span());
    code.pipelines.iter().find(|pipeline| pipeline.operand == span)
}

/// Writes expressions so that two of them have the same text when they read the same thing:
/// without spaces nor needless parentheses, and with `this.` before the properties.
///
/// Its methods return `None` for what angular-eslint never takes for the same.
struct Writer<'v, 'a> {
    template: &'v Template<'a>,
    views: &'v Views<'a>,
    scope: ViewId,
    text: String,
    /// Whether it read a variable that the scope itself declares.
    reads_scope: bool,
}

impl<'a> Writer<'_, 'a> {
    fn piped(&mut self, operand: &Expression<'a>, code: &Code<'a>, pipes: &[Pipe]) -> Option<()> {
        self.unpiped(operand, code)?;
        for pipe in pipes {
            self.text.push('|');
            self.text.push_str(&pipe.name);
            let name_length = u32::try_from(pipe.name.len()).ok()?;
            let mut rest = Span::new(pipe.span.start + name_length, pipe.span.end);
            if self.template.rejected.iter().any(|it| rest.start <= it.start && it.end <= rest.end)
            {
                return None;
            }
            while let Some(argument) = self.template.first_code(rest) {
                self.text.push(':');
                self.expression(argument.expression(), argument)?;
                rest = Span::new(argument.span.end, rest.end);
            }
        }
        Some(())
    }

    fn expression(&mut self, expression: &Expression<'a>, code: &Code<'a>) -> Option<()> {
        let pipes = pipeline_of(expression, code).map_or(&[][..], |it| it.pipes.as_slice());
        if pipes.is_empty() {
            return self.unpiped(expression, code);
        }
        self.text.push('(');
        self.piped(expression, code, pipes)?;
        self.text.push(')');
        Some(())
    }

    fn unpiped(&mut self, expression: &Expression<'a>, code: &Code<'a>) -> Option<()> {
        match expression {
            Expression::ParenthesizedExpression(parentheses) => {
                let inner = &parentheses.expression;
                // They end an optional chain: `(a?.b).c` fails without an `a`
                let ends_chain = pipeline_of(inner, code).is_none() && is_optional_chain(inner);
                if ends_chain {
                    self.text.push('(');
                }
                self.expression(inner, code)?;
                if ends_chain {
                    self.text.push(')');
                }
            }
            Expression::ThisExpression(_) => self.text.push_str("this"),
            Expression::Identifier(identifier) => self.name(identifier.name.as_str()),
            Expression::NullLiteral(_) => self.text.push_str("null"),
            Expression::BooleanLiteral(literal) => {
                self.text.push_str(if literal.value { "true" } else { "false" });
            }
            Expression::NumericLiteral(literal) => self.text.push_str(&literal.value.to_string()),
            Expression::StringLiteral(literal) => self.string(literal.value.as_str()?),
            Expression::TemplateLiteral(template) => self.template(template, code)?,
            Expression::TaggedTemplateExpression(tagged) => {
                self.expression(&tagged.tag, code)?;
                self.template(&tagged.quasi, code)?;
            }
            Expression::UnaryExpression(unary) => {
                self.text.push_str(match unary.operator {
                    UnaryOperator::LogicalNot => "!(",
                    UnaryOperator::UnaryNegation => "-(",
                    UnaryOperator::UnaryPlus => "+(",
                    UnaryOperator::Typeof => "typeof(",
                    _ => return None,
                });
                self.expression(&unary.argument, code)?;
                self.text.push(')');
            }
            Expression::BinaryExpression(binary) => {
                self.operation(&binary.left, binary.operator.as_str(), &binary.right, code)?;
            }
            Expression::LogicalExpression(logical) => {
                self.operation(&logical.left, logical.operator.as_str(), &logical.right, code)?;
            }
            Expression::ConditionalExpression(conditional) => {
                self.text.push('(');
                self.expression(&conditional.test, code)?;
                self.text.push('?');
                self.expression(&conditional.consequent, code)?;
                self.text.push(':');
                self.expression(&conditional.alternate, code)?;
                self.text.push(')');
            }
            Expression::ArrayExpression(array) => {
                self.text.push('[');
                for element in &array.elements {
                    if matches!(element, ArrayExpressionElement::SpreadElement(_)) {
                        return None;
                    }
                    self.expression(element.as_expression()?, code)?;
                    self.text.push(',');
                }
                self.text.push(']');
            }
            Expression::ObjectExpression(object) => {
                self.text.push('{');
                for property in &object.properties {
                    self.property(property, code)?;
                    self.text.push(',');
                }
                self.text.push('}');
            }
            _ => self.read(expression, code)?,
        }
        Some(())
    }

    /// What reads a property, an index or the result of a call.
    fn read(&mut self, expression: &Expression<'a>, code: &Code<'a>) -> Option<()> {
        match expression {
            Expression::StaticMemberExpression(member) => {
                self.member(&member.object, member.optional, member.property.name.as_str(), code)
            }
            Expression::ComputedMemberExpression(member) => {
                self.index(&member.object, member.optional, &member.expression, code)
            }
            Expression::CallExpression(call) => self.call(call, code),
            Expression::TSNonNullExpression(assertion) => {
                self.expression(&assertion.expression, code)?;
                self.text.push('!');
                Some(())
            }
            Expression::ChainExpression(chain) => match &chain.expression {
                ChainElement::StaticMemberExpression(member) => {
                    let name = member.property.name.as_str();
                    self.member(&member.object, member.optional, name, code)
                }
                ChainElement::ComputedMemberExpression(member) => {
                    self.index(&member.object, member.optional, &member.expression, code)
                }
                ChainElement::CallExpression(call) => self.call(call, code),
                ChainElement::TSNonNullExpression(assertion) => {
                    self.expression(&assertion.expression, code)?;
                    self.text.push('!');
                    Some(())
                }
                ChainElement::PrivateFieldExpression(_) => None,
            },
            _ => None,
        }
    }

    fn name(&mut self, name: &str) {
        self.reads_scope |= self.views.declares(self.scope, name);
        let is_property = name != "undefined" && !self.views.has_local(self.scope, name);
        self.text.push_str(if is_property { "this." } else { "" });
        self.text.push_str(name);
    }

    fn string(&mut self, value: &str) {
        // Quotes in `value` must not end it
        self.text.extend(["\"", &value.escape_default().to_string(), "\""]);
    }

    fn template(&mut self, template: &TemplateLiteral<'a>, code: &Code<'a>) -> Option<()> {
        self.text.push('`');
        for quasi in &template.quasis {
            self.string(quasi.value.cooked.as_ref()?.as_str()?);
        }
        for expression in &template.expressions {
            self.text.push('$');
            self.expression(expression, code)?;
        }
        self.text.push('`');
        Some(())
    }

    fn operation(
        &mut self,
        left: &Expression<'a>,
        operator: &str,
        right: &Expression<'a>,
        code: &Code<'a>,
    ) -> Option<()> {
        self.text.push('(');
        self.expression(left, code)?;
        self.text.push(' ');
        self.text.push_str(operator);
        self.text.push(' ');
        self.expression(right, code)?;
        self.text.push(')');
        Some(())
    }

    fn property(&mut self, property: &ObjectPropertyKind<'a>, code: &Code<'a>) -> Option<()> {
        let value = match property {
            ObjectPropertyKind::ObjectProperty(property) => {
                match &property.key {
                    PropertyKey::StaticIdentifier(name) => self.string(name.name.as_str()),
                    PropertyKey::StaticStringLiteral(name) => self.string(name.value.as_str()?),
                    PropertyKey::StaticNumericLiteral(name) => self.string(&name.value.to_string()),
                    _ => return None,
                }
                self.text.push(':');
                &property.value
            }
            ObjectPropertyKind::SpreadProperty(spread) => {
                self.text.push_str("...");
                &spread.argument
            }
            ObjectPropertyKind::MethodProperty(_) => return None,
        };
        self.expression(value, code)
    }

    fn member(
        &mut self,
        object: &Expression<'a>,
        is_optional: bool,
        name: &str,
        code: &Code<'a>,
    ) -> Option<()> {
        self.expression(object, code)?;
        self.text.push_str(if is_optional { "?." } else { "." });
        self.text.push_str(name);
        Some(())
    }

    fn index(
        &mut self,
        object: &Expression<'a>,
        is_optional: bool,
        index: &Expression<'a>,
        code: &Code<'a>,
    ) -> Option<()> {
        self.expression(object, code)?;
        self.text.push_str(if is_optional { "?.[" } else { "[" });
        self.expression(index, code)?;
        self.text.push(']');
        Some(())
    }

    fn call(&mut self, call: &CallExpression<'a>, code: &Code<'a>) -> Option<()> {
        self.expression(&call.callee, code)?;
        self.text.push_str(if call.optional { "?.(" } else { "(" });
        for argument in &call.arguments {
            self.expression(argument.as_expression()?, code)?;
            self.text.push(',');
        }
        self.text.push(')');
        Some(())
    }
}

/// Whether a `?.` in it can skip the reads after it.
fn is_optional_chain(expression: &Expression<'_>) -> bool {
    match expression {
        Expression::ChainExpression(_) => true,
        Expression::TSNonNullExpression(assertion) => is_optional_chain(&assertion.expression),
        _ => false,
    }
}

#[cfg(test)]
#[path = "prefer_let_for_async_pipe_tests.rs"]
mod tests;
