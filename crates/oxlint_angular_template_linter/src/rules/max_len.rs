use std::sync::LazyLock;

use oxlint_angular_template_syntax::Span;
use regex::Regex;
use serde_json::Value;

use super::{
    Options, flag, known_options,
    lines::{comments, lines},
    pattern, whole, whole_option,
};
use crate::{Context, Rule};

/// ESLint's, which finds enough of a URL to tell there is one.
static URL: LazyLock<Option<Regex>> = LazyLock::new(|| Regex::new("[^:/?#]://[^?#]").ok());

/// The rule of ESLint, on a template.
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
        // They ignore tokens of JavaScript, which angular-eslint gives none of for a template
        for option in ["ignoreStrings", "ignoreTemplateLiterals", "ignoreRegExpLiterals"] {
            flag(named, option, false)?;
        }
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

    /// Reports `line`, whose last comment is the last of `comments`.
    fn check(&self, line: Span, comments: &[Span], context: &mut Context<'_, '_>) {
        let mut measured = line;
        let is_comment = comments.last().is_some_and(|comment| {
            let before = Span::new(line.start, comment.start.clamp(line.start, line.end));
            comment.end >= line.end && context.text(before).trim().is_empty()
        });
        if !is_comment && self.ignores_trailing_comments {
            for comment in comments.iter().rev() {
                if comment.start < line.start || comment.end < measured.end {
                    break;
                }
                let before = context.text(Span::new(line.start, comment.start)).trim_end();
                measured.end = line.start + u32::try_from(before.len()).unwrap_or(u32::MAX);
            }
        }
        let text = context.text(measured);
        if (is_comment && self.ignores_comments) || self.is_ignored(text) {
            return;
        }
        let length = self.length(text);
        let (kind, max) = match self.comment_length_max.filter(|_| is_comment) {
            Some(max) => ("comment length", max),
            None => ("length", self.length_max),
        };
        if length > max {
            context.report(
                measured,
                format!("This line has a {kind} of {length}. Maximum allowed is {max}."),
                "Break the line",
            );
        }
    }
}

impl Rule for MaxLen {
    fn check_template(&self, context: &mut Context<'_, '_>) {
        let comments = comments(context.template);
        for line in lines(context.template.source) {
            let started = comments.partition_point(|comment| comment.start <= line.end);
            self.check(line, comments.get(..started).unwrap_or_default(), context);
        }
    }
}

#[cfg(test)]
#[path = "max_len_tests.rs"]
mod tests;
