use oxc_allocator::Allocator;
use oxc_ast::ast::{Argument, Decorator, Expression, ObjectPropertyKind};
use oxc_ast_visit::{Visit, walk};
use oxc_parser::Parser;
use oxc_span::{GetSpan, SourceType};

use crate::{Span, SyntaxError, limits};

/// The `template` of an `@Component()`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InlineTemplate {
    pub span: Span,
    pub content: InlineTemplateContent,
}

/// Whether the text of a `template` is the template itself, character for character.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InlineTemplateContent {
    /// [`InlineTemplate::span`] is the template, inside the quotes.
    Verbatim,
    /// An escape sequence, a `${}` or something other than a literal: the template is not in the
    /// file as such.
    Computed,
}

/// The templates written in the components of a TypeScript file.
///
/// # Errors
/// When a limit is exceeded, or the file is not TypeScript.
pub fn inline_templates(source: &str) -> Result<Vec<InlineTemplate>, SyntaxError> {
    if !source.contains("Component") {
        return Ok(Vec::new());
    }
    limits::check(source)?;
    let allocator = Allocator::default();
    let parsed = Parser::new(&allocator, source, SourceType::ts()).parse();
    if parsed.fatal_error {
        let message = parsed.diagnostics.errors().next().map(ToString::to_string);
        return Err(SyntaxError::TypeScript {
            message: message.unwrap_or_else(|| "the file could not be parsed".to_owned()),
            span: Span::empty(0),
        });
    }
    let mut finder = TemplateFinder { source, templates: Vec::new() };
    finder.visit_program(&parsed.program);
    Ok(finder.templates)
}

struct TemplateFinder<'s> {
    source: &'s str,
    templates: Vec<InlineTemplate>,
}

impl<'a> Visit<'a> for TemplateFinder<'_> {
    fn visit_decorator(&mut self, decorator: &Decorator<'a>) {
        self.templates.extend(
            component_template(decorator).map(|template| inline_template(self.source, template)),
        );
        walk::walk_decorator(self, decorator);
    }
}

fn component_template<'d, 'a>(decorator: &'d Decorator<'a>) -> Option<&'d Expression<'a>> {
    let Expression::CallExpression(call) = &decorator.expression else { return None };
    let Expression::Identifier(callee) = &call.callee else { return None };
    if callee.name != "Component" {
        return None;
    }
    let Some(Argument::ObjectExpression(metadata)) = call.arguments.first() else { return None };
    metadata.properties.iter().find_map(|property| match property {
        ObjectPropertyKind::ObjectProperty(property)
            if property.key.static_name().is_some_and(|name| name == "template") =>
        {
            Some(&property.value)
        }
        _ => None,
    })
}

fn inline_template(source: &str, template: &Expression<'_>) -> InlineTemplate {
    let node = template.span();
    let is_literal = match template {
        Expression::StringLiteral(_) => true,
        Expression::TemplateLiteral(literal) => literal.expressions.is_empty(),
        _ => false,
    };
    let inside_quotes = Span::new(node.start + 1, node.end - 1);
    if is_literal && !inside_quotes.slice(source).contains('\\') {
        InlineTemplate { span: inside_quotes, content: InlineTemplateContent::Verbatim }
    } else {
        InlineTemplate {
            span: Span::new(node.start, node.end),
            content: InlineTemplateContent::Computed,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn templates(source: &str) -> Vec<(&str, InlineTemplateContent)> {
        inline_templates(source)
            .unwrap()
            .iter()
            .map(|template| (template.span.slice(source), template.content))
            .collect()
    }

    #[test]
    fn finds_templates_of_components() {
        use InlineTemplateContent::{Computed, Verbatim};
        let source = r#"
            @Component({ selector: 'a-b', template: `<p>{{ a }}</p>` }) class A {}
            @Component({ 'template': "<b></b>" }) export class B {}
            @Component({ template: '<i title="it\'s"></i>' }) class C {}
            @Component({ template: `<p>${text}</p>` }) class D {}
            @Component({ templateUrl: './e.html' }) class E {}
            @Directive({ template: 'no' }) class F {}
        "#;
        assert_eq!(
            templates(source),
            [
                ("<p>{{ a }}</p>", Verbatim),
                ("<b></b>", Verbatim),
                (r#"'<i title="it\'s"></i>'"#, Computed),
                ("`<p>${text}</p>`", Computed),
            ]
        );
    }

    #[test]
    fn rejects_what_is_not_typescript() {
        let error = inline_templates("@Component({ class").unwrap_err();
        assert!(matches!(error, SyntaxError::TypeScript { .. }));
    }
}
