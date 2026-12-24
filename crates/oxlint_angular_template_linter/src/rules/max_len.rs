use std::sync::LazyLock;

use oxlint_angular_template_syntax::Span;
use regex::Regex;
use serde_json::Value;

use super::{
    Options, flag, known_options,
    lines::{comments, lines},
    pattern,
    syntax_tree::Tree,
    whole, whole_option,
};
use crate::{Context, Rule, TypeScriptContext};

/// ESLint's, which finds enough of a URL to tell there is one.
static URL: LazyLock<Option<Regex>> = LazyLock::new(|| Regex::new("[^:/?#]://[^?#]").ok());

/// The rule of ESLint, on a template or on a whole TypeScript file.
#[derive(Debug)]
pub(crate) struct MaxLen {
    length_max: usize,
    /// For the lines that are only a comment, which `length_max` applies to without it.
    comment_length_max: Option<usize>,
    tab_width: usize,
    ignored: Option<Regex>,
    ignores_urls: bool,
    ignores_comments: bool,
    ignores_trailing_comments: bool,
    ignored_literals: Literals,
}

/// The literals whose lines may have any length. They are only for TypeScript: angular-eslint gives
/// no token of a template.
#[derive(Debug)]
struct Literals {
    strings: bool,
    templates: bool,
    regular_expressions: bool,
}

impl MaxLen {
    pub(crate) fn new(options: &[Value]) -> Result<Self, String> {
        let nothing = Options::new();
        let (numbers, named) = match options {
            [numbers @ .., Value::Object(named)] => (numbers, named),
            numbers => (numbers, &nothing),
        };
        if numbers.len() > 2 {
            return Err("takes a length, a tab width and an object at most".to_owned());
        }
        known_options(
            named,
            &[
                "code",
                "comments",
                "tabWidth",
                "ignorePattern",
                "ignoreComments",
                "ignoreTrailingComments",
                "ignoreUrls",
                "ignoreStrings",
                "ignoreTemplateLiterals",
                "ignoreRegExpLiterals",
            ],
        )?;
        let number = |index: usize, option, default| match numbers.get(index) {
            Some(number) => whole(number, option),
            None => whole_option(named, option, default),
        };
        let comment_length_max = whole_option(named, "comments", 0)?;
        let ignores_comments = flag(named, "ignoreComments", false)?;
        Ok(Self {
            length_max: number(0, "code", 80)?,
            comment_length_max: (comment_length_max > 0).then_some(comment_length_max),
            tab_width: number(1, "tabWidth", 4)?,
            ignored: pattern(named, "ignorePattern")?.filter(|it| !it.as_str().is_empty()),
            ignores_urls: flag(named, "ignoreUrls", false)?,
            ignores_comments,
            ignores_trailing_comments: ignores_comments
                || flag(named, "ignoreTrailingComments", false)?,
            ignored_literals: Literals {
                strings: flag(named, "ignoreStrings", false)?,
                templates: flag(named, "ignoreTemplateLiterals", false)?,
                regular_expressions: flag(named, "ignoreRegExpLiterals", false)?,
            },
        })
    }

    fn is_ignored(&self, text: &str) -> bool {
        let is_match = |regex: &Option<Regex>| regex.as_ref().is_some_and(|it| it.is_match(text));
        is_match(&self.ignored) || (self.ignores_urls && is_match(&URL))
    }

    /// The number of characters of `text`, with tabs up to the next tab stop.
    fn length(&self, text: &str) -> usize {
        let mut length = 0;
        // ESLint places tab stops by UTF-16 units, and counts characters
        let mut column = 0_usize;
        for character in text.chars() {
            if character == '\t' {
                let past_stop = column.checked_rem(self.tab_width).unwrap_or(0);
                length += self.tab_width - past_stop;
                column += self.tab_width - past_stop;
            } else {
                length += 1;
                column += character.len_utf16();
            }
        }
        length
    }

    /// What is too long of `line`, whose last comment is the last of `comments`.
    fn check(&self, line: Span, comments: &[Span], source: &str) -> Option<(Span, String)> {
        let mut measured = line;
        let is_comment = comments.last().is_some_and(|comment| {
            let before = Span::new(line.start, comment.start.clamp(line.start, line.end));
            comment.end >= line.end && before.slice(source).trim().is_empty()
        });
        if !is_comment && self.ignores_trailing_comments {
            for comment in comments.iter().rev() {
                if comment.start < line.start || comment.end < measured.end {
                    break;
                }
                let before = Span::new(line.start, comment.start).slice(source).trim_end();
                measured.end = line.start + u32::try_from(before.len()).unwrap_or(u32::MAX);
            }
        }
        let text = measured.slice(source);
        if (is_comment && self.ignores_comments) || self.is_ignored(text) {
            return None;
        }
        let length = self.length(text);
        let (kind, max) = match self.comment_length_max.filter(|_| is_comment) {
            Some(max) => ("comment length", max),
            None => ("length", self.length_max),
        };
        (length > max).then(|| {
            let message = format!("This line has a {kind} of {length}. Maximum allowed is {max}.");
            (measured, message)
        })
    }

    fn check_all(&self, source: &str, comments: &[Span]) -> Vec<(Span, String)> {
        let lines = lines(source).into_iter();
        let problems = lines.filter_map(|line| {
            let started = comments.partition_point(|comment| comment.start <= line.end);
            self.check(line, comments.get(..started).unwrap_or_default(), source)
        });
        problems.collect()
    }
}

impl Literals {
    /// Where those of a file are, in order.
    fn spans(&self, tree: &Tree) -> Vec<Span> {
        let is_ignored = |id: &usize| match tree.kind(*id) {
            "TemplateElement" => self.templates,
            "Literal" if tree.value(*id, "regex").is_some() => self.regular_expressions,
            "Literal" => self.strings && tree.text(*id, "value").is_some(),
            _ => false,
        };
        let mut spans =
            (0..tree.nodes.len()).filter(is_ignored).map(|id| tree.span(id)).collect::<Vec<_>>();
        spans.sort_unstable_by_key(|span| span.start);
        spans
    }
}

impl Rule for MaxLen {
    fn check_template(&self, context: &mut Context<'_, '_>) {
        let source = context.template.source;
        for (span, message) in self.check_all(source, &comments(context.template)) {
            context.report(span, message, "Break the line");
        }
    }

    fn check_typescript(&self, context: &mut TypeScriptContext<'_>) {
        let source = context.source;
        let hashbang = source.starts_with("#!").then(|| lines(source).into_iter().next()).flatten();
        let comments = context.comments().iter().map(|comment| comment.span);
        let comments = hashbang.into_iter().chain(comments).collect::<Vec<_>>();
        let problems = self.check_all(source, &comments);
        let Literals { strings, templates, regular_expressions } = self.ignored_literals;
        let ignores_literals = strings || templates || regular_expressions;
        let literals = if ignores_literals && !problems.is_empty() {
            self.ignored_literals.spans(context.tree())
        } else {
            Vec::new()
        };
        for (span, message) in problems {
            // The part measured ends before a trailing comment, and so do the literals of the line
            let before = literals.partition_point(|literal| literal.start <= span.end);
            let last = before.checked_sub(1).and_then(|last| literals.get(last));
            if last.is_none_or(|literal| literal.end < span.start) {
                context.report(span, message);
            }
        }
    }

    fn is_for_inline_templates(&self) -> bool {
        false
    }
}

#[cfg(test)]
#[path = "max_len_tests.rs"]
mod tests;
