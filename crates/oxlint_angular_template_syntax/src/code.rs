use std::ops::Range;

use oxc_allocator::Allocator;
use oxc_ast::ast::Expression;
use oxc_parser::Parser;
use oxc_span::SourceType;

use crate::{
    Span,
    limits::EXPRESSION_BYTES_MAX,
    pipes::{self, PipeRun},
    rewrite::rewrite,
    source_text::SourceText,
};

/// A piece of TypeScript in a template: a binding's value, a statement or a pipe's argument.
///
/// Its pipes are listed apart, because TypeScript would read `|` as a bitwise or. In the parsed
/// expression each run of pipes is blank and only its operand is left.
#[derive(Debug)]
pub struct Code<'a> {
    pub span: Span,
    pub pipelines: Vec<Pipeline>,
    expression: Expression<'a>,
    text: SourceText,
}

impl<'a> Code<'a> {
    #[must_use]
    pub fn expression(&self) -> &Expression<'a> {
        &self.expression
    }

    /// Whether a pipe applies inside a node of [`Code::expression`], which does not show it.
    #[must_use]
    pub fn has_pipe_in(&self, node: oxc_span::Span) -> bool {
        let node = self.source_span(node);
        self.pipelines.iter().any(|pipeline| {
            node.start <= pipeline.operand.start && pipeline.operand.end <= node.end
        })
    }

    /// Where a node of [`Code::expression`] is in the template.
    #[must_use]
    pub fn source_span(&self, node: oxc_span::Span) -> Span {
        self.text.source_span(node.start, node.end)
    }
}

/// `operand | pipe:argument | pipe`.
#[derive(Debug)]
pub struct Pipeline {
    pub operand: Span,
    /// The parentheses that hold the pipeline and nothing else.
    pub parentheses: Option<Span>,
    /// Never empty.
    pub pipes: Vec<Pipe>,
}

/// The arguments are [`Code`]s of their own in [`crate::Template::codes`].
#[derive(Debug)]
pub struct Pipe {
    pub name: String,
    /// From the name to the end of the last argument.
    pub span: Span,
}

/// Where to read code, and whether Angular decodes its character references first.
#[derive(Clone, Copy, Debug)]
pub(crate) struct CodeSite {
    pub(crate) span: Span,
    pub(crate) decode: bool,
}

/// Reads the code at `site` and the arguments of its pipes into `codes`, in source order.
/// Pushes the span of code TypeScript does not parse to `rejected`.
pub(crate) fn read<'a>(
    allocator: &'a Allocator,
    source: &str,
    site: CodeSite,
    codes: &mut Vec<Code<'a>>,
    rejected: &mut Vec<Span>,
) {
    let mut pending = vec![site];
    while let Some(CodeSite { span, decode }) = pending.pop() {
        if (span.end - span.start) as usize > EXPRESSION_BYTES_MAX {
            rejected.push(span);
            continue;
        }
        let text = rewrite(SourceText::read(source, span, decode));
        let runs = pipes::find(&text.text);
        let source_span = |range: &Range<usize>| {
            text.source_span(text_offset(range.start), text_offset(range.end))
        };
        let arguments = runs.iter().flat_map(|run| &run.pipes).flat_map(|pipe| &pipe.arguments);
        let mut arguments = arguments
            .map(|argument| CodeSite { span: source_span(argument), decode })
            .collect::<Vec<_>>();
        arguments.sort_unstable_by_key(|argument| std::cmp::Reverse(argument.span.start));
        pending.append(&mut arguments);

        let typescript = allocator.alloc_str(&blank_pipes(&text.text, &runs));
        let Ok(expression) =
            Parser::new(allocator, typescript, SourceType::ts()).parse_expression()
        else {
            rejected.push(span);
            continue;
        };
        let pipelines = runs
            .iter()
            .map(|run| Pipeline {
                operand: source_span(&run.operand),
                parentheses: run.parentheses.as_ref().map(source_span),
                pipes: run
                    .pipes
                    .iter()
                    .map(|pipe| Pipe {
                        name: text.text.get(pipe.name.clone()).unwrap_or_default().to_owned(),
                        span: source_span(&(pipe.name.start..pipe.end)),
                    })
                    .collect(),
            })
            .collect();
        codes.push(Code { span, pipelines, expression, text });
    }
}

/// `text` with spaces in place of its pipes, so that every other position stays the same.
fn blank_pipes(text: &str, runs: &[PipeRun]) -> String {
    let mut blanked = text.to_owned();
    for run in runs {
        let tail = run.tail();
        blanked.replace_range(tail.clone(), &" ".repeat(tail.len()));
    }
    blanked
}

/// Code is at most [`EXPRESSION_BYTES_MAX`] long and rewriting adds little to it, which fits.
fn text_offset(bytes: usize) -> u32 {
    u32::try_from(bytes).unwrap_or(u32::MAX)
}
