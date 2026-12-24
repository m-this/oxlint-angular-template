use oxc_allocator::Allocator;
use oxc_htmlish_parser::{
    DiagnosticKind, Dialect, Parser, Span,
    ast::{
        self, AngularAttribute, AngularBlock, AngularBlockKind, AngularBlockParameter,
        AngularBlockParameterKind, AngularExpression, AngularTemplateBinding, Attribute,
        AttributeKind, Element, NodeId, NodeKind, Root,
    },
};

use crate::{
    SyntaxError,
    code::{self, Code, CodeSite},
    expression::{ExpressionKind, trim},
    limits,
    source_text::{SourceText, offset},
};

/// A parsed template.
#[derive(Debug)]
pub struct Template<'a> {
    pub source: &'a str,
    pub root: Root<'a>,
    /// Every piece of code, by its start in the source.
    pub codes: Vec<Code<'a>>,
    /// Bindings whose code Angular or TypeScript does not accept: they are in no [`Code`].
    pub rejected: Vec<Span>,
    /// What Angular reads in ICU messages, by its start. The rest of a message is not in `root`,
    /// where its nodes are blank: nothing checks it, as in angular-eslint.
    pub message_codes: Vec<MessageCode>,
}

#[derive(Clone, Copy, Debug)]
pub struct MessageCode {
    pub span: Span,
    pub kind: ExpressionKind,
}

impl<'a> Template<'a> {
    /// # Errors
    /// When a limit is exceeded, or the markup is broken.
    pub fn parse(allocator: &'a Allocator, source: &'a str) -> Result<Self, SyntaxError> {
        limits::check(source)?;
        let mut root =
            Parser::new(allocator, source, Dialect::Angular).parse().map_err(|error| {
                if error.kind == DiagnosticKind::InvalidIcu
                    && let Some(error) = unknown_block(source, error.span)
                {
                    return error;
                }
                let at = format!(" at {}..{}", error.span.start, error.span.end);
                let message = error.to_string();
                let message = message.strip_suffix(&at).unwrap_or(&message).to_owned();
                SyntaxError::Template { message, span: error.span }
            })?;
        let message_codes = take_messages(&mut root);
        let mut sites = Sites::default();
        for node in &root.nodes {
            sites.node(source, &node.kind, node.span);
        }
        let mut codes = Vec::new();
        let mut rejected = sites.rejected;
        for site in sites.found {
            code::read(allocator, source, site, &mut codes, &mut rejected);
        }
        rejected.sort_unstable_by_key(|span| span.start);
        Ok(Self { source, root, codes, rejected, message_codes })
    }

    pub fn elements(&self) -> impl Iterator<Item = &Element<'a>> {
        self.root.nodes.iter().filter_map(|node| match &node.kind {
            NodeKind::Element(element) => Some(&**element),
            _ => None,
        })
    }

    pub fn blocks(&self) -> impl Iterator<Item = (NodeId, &AngularBlock<'a>)> {
        self.root.nodes.iter().enumerate().filter_map(|(index, node)| match &node.kind {
            NodeKind::AngularBlock(block) => Some((NodeId::from_index(index), &**block)),
            _ => None,
        })
    }

    /// The text at `span` with its character references decoded, as far as they are known here.
    #[must_use]
    pub fn decoded(&self, span: Span) -> String {
        SourceText::read(self.source, span, true).text
    }

    /// The code of an attribute's value, or its first piece.
    #[must_use]
    pub fn attribute_code(&self, attribute: &Attribute<'a>) -> Option<&Code<'a>> {
        self.first_code(attribute.value?.span)
    }

    /// The first piece of code in `within`, unless code before it was rejected.
    #[must_use]
    pub fn first_code(&self, within: Span) -> Option<&Code<'a>> {
        let first = self.codes.partition_point(|code| code.span.start < within.start);
        let code = self.codes.get(first).filter(|code| code.span.end <= within.end)?;
        let first = self.rejected.partition_point(|span| span.start < within.start);
        let is_readable = self.rejected.get(first).is_none_or(|it| it.start > code.span.start);
        is_readable.then_some(code)
    }
}

/// The error for the `{` at `brace` when a block starts there. Angular only knows its own blocks, and
/// reads the `{` after another name as the start of an ICU message.
fn unknown_block(source: &str, brace: Span) -> Option<SyntaxError> {
    let mut head = source.get(..brace.start as usize)?.trim_end();
    if head.ends_with(')') {
        let mut depth = 0_usize;
        let open = head.bytes().rposition(|byte| {
            match byte {
                b')' => depth += 1,
                b'(' => depth -= 1,
                _ => {}
            }
            depth == 0
        })?;
        head = head.get(..open)?.trim_end();
    }
    let (before, name) = head.rsplit_once('@')?;
    let is_name = name.starts_with(|first: char| first.is_ascii_alphabetic())
        && name.chars().all(|it| it.is_ascii_alphanumeric() || matches!(it, '_' | '-' | ' '));
    // An email address
    let is_in_word = before.ends_with(|last: char| last.is_alphanumeric());
    (is_name && !is_in_word).then(|| SyntaxError::Template {
        message: format!("Unrecognized block @{name}."),
        span: Span::new(offset(before.len()), brace.end),
    })
}

/// Blanks what is in the ICU messages of `root`, and returns the code that was there.
fn take_messages(root: &mut Root<'_>) -> Vec<MessageCode> {
    let mut codes = Vec::new();
    let mut add = |span, kind| codes.push(MessageCode { span, kind });
    // For each node, whether its children are in a message. Nodes come after their parent
    let mut holds_message = Vec::<bool>::with_capacity(root.nodes.len());
    for node in &mut root.nodes {
        let parent = node.parent.and_then(|parent| holds_message.get(parent.index()));
        let is_in_message = parent.copied().unwrap_or(false);
        let is_message = matches!(node.kind, NodeKind::AngularIcu(_));
        holds_message.push(is_in_message || is_message);
        match &node.kind {
            NodeKind::AngularIcu(icu) => add(icu.expression, ExpressionKind::Block),
            NodeKind::Interpolation(_) if is_in_message => {
                add(ast::Interpolation::expression(node.span), ExpressionKind::Interpolation);
            }
            NodeKind::Element(element) if is_in_message => {
                let attributes = element.attributes.iter();
                let interpolations = attributes.filter_map(|attribute| match &attribute.kind {
                    AttributeKind::Angular(AngularAttribute::Interpolation(all)) => Some(all),
                    _ => None,
                });
                for interpolation in interpolations.flat_map(|all| all.iter()) {
                    add(interpolation.expression, ExpressionKind::Interpolation);
                }
            }
            _ => {}
        }
        if is_message {
            node.first_child = None;
            node.last_child = None;
        }
        if is_in_message {
            node.kind = NodeKind::Cdata;
        }
    }
    codes
}

/// Blocks whose first parameter is an expression, or starts with one.
const EXPRESSION_BLOCKS: [AngularBlockKind; 5] = [
    AngularBlockKind::If,
    AngularBlockKind::ElseIf,
    AngularBlockKind::For,
    AngularBlockKind::Switch,
    AngularBlockKind::Case,
];

/// The expression in a block's parameter that the parser gave no reading of, if it holds one:
/// `hydrate never` and `minimum 1s` do not.
fn unread_expression(
    source: &str,
    block: AngularBlockKind,
    index: usize,
    parameter: Span,
) -> Option<Span> {
    if block == AngularBlockKind::Error {
        let condition = parameter.slice(source).strip_prefix("when")?;
        let start = parameter.start + 4;
        return condition
            .starts_with(char::is_whitespace)
            .then_some(Span::new(start, parameter.end));
    }
    (index == 0 && EXPRESSION_BLOCKS.contains(&block)).then_some(parameter)
}

/// Where the code of a template is.
#[derive(Debug, Default)]
struct Sites {
    found: Vec<CodeSite>,
    rejected: Vec<Span>,
}

impl Sites {
    fn node(&mut self, source: &str, kind: &NodeKind<'_>, span: Span) {
        match kind {
            NodeKind::Interpolation(interpolation) => {
                let expression = ast::Interpolation::expression(span);
                self.expression(source, interpolation.angular.as_deref(), expression, true);
            }
            NodeKind::Element(element) => {
                for attribute in &element.attributes {
                    self.attribute(source, attribute);
                }
            }
            NodeKind::AngularBlock(block) => {
                for (index, parameter) in block.parameters.iter().enumerate() {
                    let unread = unread_expression(source, block.kind, index, parameter.span);
                    self.block_parameter(source, parameter, unread);
                }
            }
            NodeKind::AngularLetDeclaration(declaration) => {
                self.expression(source, declaration.angular.as_deref(), declaration.value, false);
            }
            _ => {}
        }
    }

    fn attribute(&mut self, source: &str, attribute: &Attribute<'_>) {
        let AttributeKind::Angular(kind) = &attribute.kind else { return };
        let Some(value) = attribute.value.map(|value| value.span) else { return };
        match kind {
            AngularAttribute::Property(expression, _) | AngularAttribute::TwoWay(expression, _) => {
                self.expression(source, expression.as_deref(), value, true);
            }
            AngularAttribute::Event(Some(action), _) => {
                let statements = action.statements.iter();
                self.found
                    .extend(statements.map(|code| CodeSite { span: code.span, decode: true }));
            }
            AngularAttribute::Event(None, _) => self.expression(source, None, value, true),
            AngularAttribute::Template(None) => {
                if !value.slice(source).trim().is_empty() {
                    self.rejected.push(value);
                }
            }
            AngularAttribute::Template(Some(bindings)) => {
                for binding in bindings.iter() {
                    if let AngularTemplateBinding::Expression {
                        expression: Some(span),
                        angular,
                        ..
                    } = binding
                    {
                        self.expression(source, angular.as_deref(), *span, true);
                    }
                }
            }
            AngularAttribute::Interpolation(interpolations) => {
                for interpolation in interpolations.iter() {
                    let angular = interpolation.angular.as_deref();
                    self.expression(source, angular, interpolation.expression, true);
                }
            }
            AngularAttribute::I18n => {}
        }
    }

    fn block_parameter(
        &mut self,
        source: &str,
        parameter: &AngularBlockParameter<'_>,
        unread: Option<Span>,
    ) {
        match &parameter.kind {
            AngularBlockParameterKind::ForOf { expression, angular, .. }
            | AngularBlockParameterKind::Track { expression, angular }
            | AngularBlockParameterKind::When { expression, angular, .. } => {
                self.expression(source, angular.as_deref(), *expression, false);
            }
            AngularBlockParameterKind::Plain(Some(expression)) => {
                self.expression(source, Some(&**expression), parameter.span, false);
            }
            AngularBlockParameterKind::On { triggers, .. } => {
                for options in triggers.iter().filter_map(|trigger| trigger.options.as_deref()) {
                    self.expression(source, Some(options), parameter.span, false);
                }
            }
            AngularBlockParameterKind::Plain(None) => {
                if let Some(span) = unread {
                    self.expression(source, None, span, false);
                }
            }
            AngularBlockParameterKind::Let(_) | AngularBlockParameterKind::As { .. } => {}
        }
    }

    /// The code `angular` found in `whole`, or all of it when the parser did not follow: it may
    /// still be valid (`a ? b : c | p:1`), and what is not is rejected when it is read.
    fn expression(
        &mut self,
        source: &str,
        angular: Option<&AngularExpression<'_>>,
        whole: Span,
        decode: bool,
    ) {
        let span = angular.map_or_else(|| trim(source, whole), expression_span);
        if !span.is_empty() && !span.slice(source).starts_with("//") {
            self.found.push(CodeSite { span, decode });
        }
    }
}

/// From the code to the end of the last pipe, without the comment after them.
fn expression_span(expression: &AngularExpression<'_>) -> Span {
    let end = expression.pipes.last().map_or(expression.code.span.end, |pipe| {
        pipe.arguments.last().map_or(pipe.name.end, |argument| argument.span.end)
    });
    Span::new(expression.code.span.start, end)
}

#[cfg(test)]
mod tests {
    use oxc_ast::ast::Expression;
    use oxc_span::GetSpan;

    use super::*;

    fn codes(source: &str) -> Vec<String> {
        let allocator = Allocator::default();
        let template = Template::parse(&allocator, source).unwrap();
        assert!(template.codes.is_sorted_by_key(|code| code.span.start), "{source}");
        assert_eq!(template.rejected, [], "{source}");
        template.codes.iter().map(|code| code.span.slice(source).to_owned()).collect()
    }

    #[test]
    fn finds_code_in_every_kind_of_binding() {
        let cases: [(&str, &[&str]); 14] = [
            ("<p>{{ a }} and {{ b | p:c }}</p>", &["a", "b | p:c", "c"]),
            ("<p [x]=\"a\" bind-y=\"b\"></p>", &["a", "b"]),
            ("<p (x)=\"a(); b = c;\"></p>", &["a()", "b = c"]),
            ("<p [(x)]=\"a.b\"></p>", &["a.b"]),
            ("<p title=\"{{ a }}-{{ b }}\"></p>", &["a", "b"]),
            ("<p *ngFor=\"let a of b | async; trackBy: c\"></p>", &["b | async", "c"]),
            ("@if (a; as b) {} @else if (c) {}", &["a", "c"]),
            ("@for (a of b; track a.id) {} @empty {}", &["b", "a.id"]),
            ("@switch (a) { @case (1) {} @default {} }", &["a", "1"]),
            ("@defer (when a; prefetch on idle) {} @placeholder (minimum 1s) {}", &["a"]),
            ("@boundary {} @error (when a.b; as c) {}", &["a.b"]),
            ("@let a = b | async;", &["b | async"]),
            ("{{ a ? b : c | p:d }}", &["a ? b : c | p:d", "d"]),
            ("<p #ref i18n=\"a|b\" class=\"c\"></p>", &[]),
        ];
        for (source, expected) in cases {
            assert_eq!(codes(source), expected, "{source}");
        }
    }

    #[test]
    fn finds_code_only_angular_accepts() {
        let source = "{{ { `a b`: delete(c) } | p:class }}<p [x]=\"a ?? &quot;b&quot; || c\"></p>";
        assert_eq!(
            codes(source),
            ["{ `a b`: delete(c) } | p:class", "class", "a ?? &quot;b&quot; || c"]
        );
        let allocator = Allocator::default();
        let template = Template::parse(&allocator, source).unwrap();
        let expression = template.codes.last().unwrap().expression();
        let Expression::LogicalExpression(or) = expression else { panic!("{expression:?}") };
        let left = template.codes.last().unwrap().source_span(or.left.span());
        assert_eq!(left.slice(source), "a ?? &quot;b&quot;");
    }

    #[test]
    fn reports_code_nothing_accepts() {
        for source in [
            "{{ a b }}",
            "<p [x]=\"a +\"></p>",
            "<p (x)=\"b c\"></p>",
            "<p *x=\"(a\"></p>",
            "{{ (a }}",
            "@let a = b c;",
            "@if (a b) {}",
            "@for (a b) {}",
        ] {
            let allocator = Allocator::default();
            let template = Template::parse(&allocator, source).unwrap();
            assert_eq!(template.codes.len(), 0, "{source}");
            assert_eq!(template.rejected.len(), 1, "{source}");
        }
    }

    #[test]
    fn a_rejected_expression_hides_the_code_of_its_pipes() {
        let allocator = Allocator::default();
        let template = Template::parse(&allocator, "{{ a }} {{ b c | p:d }}").unwrap();
        let first = |start, end| {
            let code = template.first_code(Span::new(start, end));
            code.map(|code| code.span.slice(template.source))
        };
        assert_eq!(first(0, 7), Some("a"));
        assert_eq!(first(8, 23), None);
    }

    #[test]
    fn rejects_broken_markup_and_deep_nesting() {
        let allocator = Allocator::default();
        let error = Template::parse(&allocator, "@if (a) { <p>").unwrap_err();
        assert!(matches!(error, SyntaxError::Template { .. }), "{error}");
        let deep = format!("{{{{ {}a{} }}}}", "(".repeat(300), ")".repeat(300));
        assert_eq!(Template::parse(&allocator, &deep).unwrap_err(), SyntaxError::NestingTooDeep);
    }

    #[test]
    fn worst_case_code_fits_in_the_documented_stack() {
        let bytes = limits::EXPRESSION_BYTES_MAX;
        let nested = limits::NESTING_DEPTH_MAX - 2;
        let sources = [
            format!("{{{{{}a}}}}", "!".repeat(bytes - 1)),
            format!("{{{{{}a}}}}", "- ".repeat(bytes / 2 - 1)),
            format!("{{{{a{}}}}}", "+a".repeat(bytes / 2 - 1)),
            format!("{{{{a{}}}}}", "?a:a".repeat(bytes / 4 - 1)),
            format!("{{{{a{}}}}}", ".a".repeat(bytes / 2 - 1)),
            format!("{{{{{}a{}}}}}", "(".repeat(nested), "|p)".repeat(nested)),
            format!("{{{{a{}}}}}", "??a||a".repeat(bytes / 6 - 1)),
            format!("{{{{do{}}}}}", "+do".repeat(bytes / 3 - 1)),
            format!("{}a{}", "<b>".repeat(100_000), "</b>".repeat(100_000)),
        ];
        let lint = move || {
            for source in &sources {
                let allocator = Allocator::default();
                let template = Template::parse(&allocator, source).unwrap();
                assert_eq!(template.rejected, []);
            }
        };
        std::thread::Builder::new()
            .stack_size(limits::STACK_BYTES_MIN)
            .spawn(lint)
            .unwrap()
            .join()
            .unwrap();
    }
}
