use oxc_allocator::Allocator;
use oxc_ast::ast::{Argument, Decorator, Expression, ObjectProperty, ObjectPropertyKind, Program};
use oxc_ast_visit::{Visit, walk};
use oxc_parser::{ParseOptions, Parser};
use oxc_span::{GetSpan, SourceType};

use crate::{
    Span, SyntaxError, limits,
    source_text::from_oxc,
    static_text::{Evaluator, StaticText},
};

/// What a TypeScript file has for the linter.
#[derive(Debug)]
pub struct ComponentFile<'a> {
    pub templates: Vec<InlineTemplate>,
    pub comments: Vec<TypeScriptComment>,
    program: Program<'a>,
}

impl ComponentFile<'_> {
    /// The file as the JSON of an [ESTree](https://github.com/estree/estree) with the nodes and
    /// the names typescript-eslint has, on one line. Positions are in bytes.
    #[must_use]
    pub fn estree_json(&self) -> String {
        self.program.to_estree_json(true, false)
    }
}

#[derive(Clone, Copy, Debug)]
pub struct TypeScriptComment {
    pub span: Span,
    /// Without the `//`, or the `/*` and `*/`.
    pub content: Span,
}

/// The `template` of an `@Component()`.
#[derive(Debug)]
pub struct InlineTemplate {
    /// The value of `template` in the file.
    pub span: Span,
    /// The whole `template` property, or the value of the constant it names.
    pub definition: Span,
    text: Option<StaticText>,
}

impl InlineTemplate {
    /// The template: escape sequences are decoded, and constants of the file are in place of the
    /// `${}` they are in. `None` when it is not made of literals.
    #[must_use]
    pub fn source(&self) -> Option<&str> {
        self.text.as_ref().map(|text| text.text.text.as_str())
    }

    /// Where [`InlineTemplate::source`] has a placeholder, because the value of a `${}` is not
    /// known. In source order.
    #[must_use]
    pub fn holes(&self) -> &[Span] {
        self.text.as_ref().map_or(&[], |text| &text.holes)
    }

    /// Where a part of [`InlineTemplate::source`] is in the file. A part of a `${}` is all of it.
    #[must_use]
    pub fn source_span(&self, part: Span) -> Span {
        match &self.text {
            Some(text) if !text.text.text.is_empty() => text.text.source_span(part.start, part.end),
            _ => Span::empty(self.span.start),
        }
    }

    /// Where to change a part of [`InlineTemplate::source`] in the file, and the quote of the
    /// literal it is in. `None` for a part with an escape sequence or a `${}`, or in two literals.
    #[must_use]
    pub fn editable_span(&self, part: Span) -> Option<(Span, char)> {
        self.text.as_ref()?.editable_span(part)
    }
}

/// Reads a TypeScript file, and the templates written in its components.
///
/// # Errors
/// When a limit is exceeded, or the file is not TypeScript.
pub fn component_file<'a>(
    allocator: &'a Allocator,
    source: &'a str,
) -> Result<ComponentFile<'a>, SyntaxError> {
    limits::check(source)?;
    let parsed = Parser::new(allocator, source, SourceType::ts())
        .with_options(ParseOptions { preserve_parens: false, ..ParseOptions::default() })
        .parse();
    if parsed.fatal_error {
        let message = parsed.diagnostics.errors().next().map(ToString::to_string);
        return Err(SyntaxError::TypeScript {
            message: message.unwrap_or_else(|| "the file could not be parsed".to_owned()),
            span: Span::empty(0),
        });
    }
    let evaluator = Evaluator::new(source, &parsed.program);
    let mut finder = TemplateFinder { evaluator, templates: Vec::new() };
    finder.visit_program(&parsed.program);
    let comments = parsed.program.comments.iter().map(|comment| TypeScriptComment {
        span: from_oxc(comment.span),
        content: from_oxc(comment.content_span()),
    });
    let (templates, comments) = (finder.templates, comments.collect());
    Ok(ComponentFile { templates, comments, program: parsed.program })
}

struct TemplateFinder<'p, 'a> {
    evaluator: Evaluator<'p, 'a>,
    templates: Vec<InlineTemplate>,
}

impl<'a> Visit<'a> for TemplateFinder<'_, 'a> {
    fn visit_decorator(&mut self, decorator: &Decorator<'a>) {
        if let Some(property) = component_template(decorator) {
            let constant = self.evaluator.constant(&property.value);
            self.templates.push(InlineTemplate {
                span: from_oxc(property.value.span()),
                definition: from_oxc(constant.map_or(property.span, GetSpan::span)),
                text: self.evaluator.text(constant.unwrap_or(&property.value)),
            });
        }
        walk::walk_decorator(self, decorator);
    }
}

fn component_template<'d, 'a>(decorator: &'d Decorator<'a>) -> Option<&'d ObjectProperty<'a>> {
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
            Some(&**property)
        }
        _ => None,
    })
}

#[cfg(test)]
mod tests {
    use std::fmt::Write as _;

    use super::*;

    fn read(source: &str) -> Result<Vec<InlineTemplate>, SyntaxError> {
        component_file(&Allocator::default(), source).map(|file| file.templates)
    }

    fn templates(source: &str) -> Vec<Option<String>> {
        let templates = read(source).unwrap();
        templates.iter().map(|template| template.source().map(str::to_owned)).collect()
    }

    /// The template of a component, after `before`.
    fn template(before: &str, template: &str) -> Option<String> {
        let source = format!("{before}\n@Component({{ template: {template} }}) class A {{}}");
        templates(&source).pop().unwrap()
    }

    #[test]
    fn finds_templates_of_components() {
        let source = r#"
            @Component({ selector: 'a-b', template: `<p>{{ a }}</p>` }) class A {}
            @Component({ 'template': "<b></b>" }) export class B {}
            @Component({ template: '<i title="it\'s"></i>' }) class C {}
            @Component({ template: read('d.html') }) class D {}
            @Component({ templateUrl: './e.html' }) class E {}
            @Directive({ template: 'no' }) class F {}
        "#;
        let expected =
            [Some("<p>{{ a }}</p>"), Some("<b></b>"), Some("<i title=\"it's\"></i>"), None];
        assert_eq!(templates(source), expected.map(|template| template.map(str::to_owned)));
    }

    #[test]
    fn inserts_the_constants_of_the_file() {
        let cases = [
            ("const a = 'x';", "`<p>${a}</p>`", "<p>x</p>"),
            ("export const a = `x` as const;", "`-${a}`", "-x"),
            ("const a = 'x', b = `${a}-${12}`;", "`${b}${b}`", "x-12x-12"),
            ("const a = `<p>\\n</p>`;", "a", "<p>\n</p>"),
            ("const a = 'x';", "'<p>' + a + (\n '</p>')", "<p>x</p>"),
            ("", "`${'a'}${'\\''}`", "a'"),
            ("", "''", ""),
        ];
        for (before, written, expected) in cases {
            assert_eq!(template(before, written).as_deref(), Some(expected), "{before} {written}");
        }
    }

    #[test]
    fn leaves_a_hole_for_what_is_not_known() {
        for before in [
            "",
            "import { a } from './a';",
            "let a = 'x';",
            "const a = read();",
            "const a = 0x10;",
            "const a = `${a}`;",
            "const a = `${c}`, c = `${a}`;",
            "const a = 'x'; function f(a: string) {}",
            "const a = 'x'; class B<T> { b(c = (a) => a) {} }",
            "const { a } = { a: 'x' };",
        ] {
            let source = template(before, "`<p>${a}</p>${b}${a}`");
            assert_eq!(source.as_deref(), Some("<p>oxlint0</p>oxlint1oxlint0"), "{before}");
        }
        let sum = template("const a = 1;", "a + 2 + '3'");
        assert_eq!(sum.as_deref(), Some("oxlint0oxlint13"));
        for unknown in ["a", "a + b", "`${a}`", "html`<p></p>`", "['a'].join('')", "a ? 'b' : 'c'"]
        {
            assert_eq!(template("", unknown), None, "{unknown}");
        }
    }

    #[test]
    fn constants_made_of_constants_stay_small() {
        let mut source = "const a0 = 'aaaaaaaaaaaaaaaa';\n".to_owned();
        for index in 1..200 {
            let before = index - 1;
            writeln!(source, "const a{index} = `${{a{before}}}${{a{before}}}`;").unwrap();
        }
        for name in ["a30", "a199"] {
            let source = template(&source, &format!("`<p>${{{name}}}</p>`"));
            assert_eq!(source.as_deref(), Some("<p>oxlint0</p>"));
        }
    }

    #[test]
    fn maps_positions_to_the_file() {
        let source = r#"
            const é = 'b == c';
            @Component({ template: '\t<p title="it\'s {{ a == b }}">' + `{{ ${é} }}</p>${d}` })
            class A {}
        "#;
        let templates = read(source).unwrap();
        let [template] = templates.as_slice() else { panic!("one template") };
        let text = template.source().unwrap();
        assert_eq!(text, "\t<p title=\"it's {{ a == b }}\">{{ b == c }}</p>oxlint0");
        let at = |part: &str| {
            let start = u32::try_from(text.find(part).unwrap()).unwrap();
            let end = start + u32::try_from(part.len()).unwrap();
            template.source_span(Span::new(start, end)).slice(source)
        };
        assert_eq!(at("a == b"), "a == b");
        assert_eq!(at("it's"), r"it\'s");
        assert_eq!(at("\t<p"), r"\t<p");
        assert_eq!(at("b == c"), "${é}");
        assert_eq!(at("== c"), "${é}");
        assert_eq!(at("oxlint0"), "${d}");
        assert_eq!(at("\">{{"), "\">' + `{{");
    }

    #[test]
    fn edits_only_what_one_literal_has_as_it_is() {
        let source = r"
            const b = 'x == y';
            @Component({ template: '\t<p>it\'s</p>' + `<i>${b}</i>` }) class A {}
        ";
        let templates = read(source).unwrap();
        let [template] = templates.as_slice() else { panic!("one template") };
        let text = template.source().unwrap();
        assert_eq!(text, "\t<p>it's</p><i>x == y</i>");
        let at = |part: &str| {
            let start = u32::try_from(text.find(part).unwrap()).unwrap();
            let end = start + u32::try_from(part.len()).unwrap();
            let (span, quote) = template.editable_span(Span::new(start, end))?;
            Some((span.slice(source), quote))
        };
        assert_eq!(at("<p>it"), Some(("<p>it", '\'')));
        assert_eq!(at("<i>"), Some(("<i>", '`')));
        for part in ["\t<p>", "it's", "</p><i>", "x == y", "==", "y</i>"] {
            assert_eq!(at(part), None, "{part}");
        }
        // Between an escape sequence and the text next to it, on both sides
        for (at, before) in [(1, "<p>it"), (6, r"\'s</p>")] {
            let (span, _) = template.editable_span(Span::empty(at)).unwrap();
            assert!(source[span.start as usize..].starts_with(before), "{at}");
        }
    }

    #[test]
    fn rejects_what_is_not_typescript() {
        let error = read("@Component({ class").unwrap_err();
        assert!(matches!(error, SyntaxError::TypeScript { .. }));
    }
}
