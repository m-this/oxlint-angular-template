use oxlint_angular_template_syntax::Span;
use serde_json::Value;

use super::{
    flag, known_options,
    lines::{comments, lines},
    whole, whole_option,
};
use crate::{Context, Rule};

const LINES_MAX_DEFAULT: usize = 300;

/// The rule of ESLint, on a template.
#[derive(Debug)]
pub(crate) struct MaxLines {
    lines_max: usize,
    skips_blank_lines: bool,
    skips_comments: bool,
}

impl MaxLines {
    pub(crate) fn new(options: &[Value]) -> Result<Self, String> {
        let (lines_max, skips_blank_lines, skips_comments) = match options {
            [] => (LINES_MAX_DEFAULT, false, false),
            [Value::Object(options)] => {
                known_options(options, &["max", "skipBlankLines", "skipComments"])?;
                (
                    whole_option(options, "max", LINES_MAX_DEFAULT)?,
                    flag(options, "skipBlankLines", false)?,
                    flag(options, "skipComments", false)?,
                )
            }
            [max] => (whole(max, "max")?, false, false),
            _ => return Err("takes a number or an object".to_owned()),
        };
        Ok(Self { lines_max, skips_blank_lines, skips_comments })
    }
}

impl Rule for MaxLines {
    fn check_template(&self, context: &mut Context<'_, '_>) {
        let mut lines = lines(context.template.source);
        // What follows the last line break is not a line
        if lines.len() > 1 && lines.last().is_some_and(|line| line.is_empty()) {
            lines.pop();
        }
        if self.skips_blank_lines {
            lines.retain(|line| !context.text(*line).trim().is_empty());
        }
        if self.skips_comments {
            // angular-eslint gives ESLint no tokens, so a comment takes its lines whole
            let comments = comments(context.template);
            lines.retain(|line| {
                let started = comments.partition_point(|comment| comment.start <= line.end);
                let last = started.checked_sub(1).and_then(|last| comments.get(last));
                last.is_none_or(|comment| comment.end < line.start)
            });
        }
        if let Some(first) = lines.get(self.lines_max) {
            let end = u32::try_from(context.template.source.len()).unwrap_or(u32::MAX);
            let (actual, max) = (lines.len(), self.lines_max);
            context.report(
                Span::new(first.start, end),
                format!("File has too many lines ({actual}). Maximum allowed is {max}."),
                "Move a part of the template to a component of its own",
            );
        }
    }
}

#[cfg(test)]
#[path = "max_lines_tests.rs"]
mod tests;
