//! `<!-- eslint-disable-next-line eqeqeq -->` and its variants.

use std::collections::BTreeMap;

use oxlint_angular_template_syntax::{Template, ast::NodeKind};

use crate::{Diagnostic, config::rule_name};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Action {
    Disable,
    Enable,
    DisableLine,
    DisableNextLine,
}

#[derive(Debug)]
struct Directive<'a> {
    action: Action,
    /// Every rule when empty.
    rules: Vec<&'a str>,
    start: u32,
    end: u32,
}

/// Removes the diagnostics that the comments of `template` disable.
///
/// `diagnostics` must be sorted by position.
pub(crate) fn apply(template: &Template<'_>, diagnostics: &mut Vec<Diagnostic>) {
    if diagnostics.is_empty() {
        return;
    }
    let directives = directives(template);
    if directives.is_empty() {
        return;
    }
    let lines = disabled_lines(template.source, &directives);
    let mut blocks = directives
        .iter()
        .filter(|directive| matches!(directive.action, Action::Disable | Action::Enable))
        .peekable();
    let mut all_disabled = false;
    let mut exceptions = BTreeMap::new();
    diagnostics.retain(|diagnostic| {
        let at = diagnostic.span.start;
        while let Some(directive) = blocks.next_if(|directive| directive.end <= at) {
            let is_disabled = directive.action == Action::Disable;
            if directive.rules.is_empty() {
                all_disabled = is_disabled;
                exceptions.clear();
            }
            exceptions.extend(directive.rules.iter().map(|rule| (*rule, is_disabled)));
        }
        let is_disabled = exceptions.get(diagnostic.rule).copied().unwrap_or(all_disabled);
        !is_disabled && !is_line_disabled(&lines, diagnostic)
    });
}

/// The lines single-line directives cover, by their start.
fn disabled_lines<'d, 'a>(
    source: &str,
    directives: &'d [Directive<'a>],
) -> Vec<(u32, u32, &'d Directive<'a>)> {
    let line_end = |from: u32| {
        let rest = source.get(from as usize..).unwrap_or_default();
        from + u32::try_from(rest.find('\n').unwrap_or(rest.len())).unwrap_or(u32::MAX)
    };
    let line_start = |from: u32| {
        let before = source.get(..from as usize).unwrap_or_default();
        u32::try_from(before.rfind('\n').map_or(0, |at| at + 1)).unwrap_or(u32::MAX)
    };
    let covered = directives.iter().filter_map(|directive| match directive.action {
        Action::DisableLine => {
            Some((line_start(directive.start), line_end(directive.end), directive))
        }
        Action::DisableNextLine => {
            let start = line_end(directive.end) + 1;
            Some((start, line_end(start), directive))
        }
        Action::Disable | Action::Enable => None,
    });
    let mut covered = covered.collect::<Vec<_>>();
    covered.sort_by_key(|(start, _, _)| *start);
    covered
}

fn is_line_disabled(lines: &[(u32, u32, &Directive<'_>)], diagnostic: &Diagnostic) -> bool {
    let at = diagnostic.span.start;
    let before = lines.partition_point(|(start, _, _)| *start <= at);
    let candidates = lines.get(..before).unwrap_or_default().iter().rev();
    candidates.take_while(|(_, end, _)| at <= *end).any(|(_, _, directive)| {
        directive.rules.is_empty() || directive.rules.contains(&diagnostic.rule)
    })
}

fn directives<'a>(template: &Template<'a>) -> Vec<Directive<'a>> {
    let comments = template.root.nodes.iter().filter_map(|node| match &node.kind {
        NodeKind::Comment(comment) if !comment.bogus => {
            directive(comment.content.slice(template.source), node.span.start, node.span.end)
        }
        _ => None,
    });
    comments.collect()
}

fn directive(comment: &str, start: u32, end: u32) -> Option<Directive<'_>> {
    // What follows `--` explains the directive
    let text = comment.split(" --").next()?.trim();
    let text = text.strip_prefix("eslint-").or_else(|| text.strip_prefix("oxlint-"))?;
    let (keyword, rules) = text.split_once(char::is_whitespace).unwrap_or((text, ""));
    let action = match keyword {
        "disable" => Action::Disable,
        "enable" => Action::Enable,
        "disable-line" => Action::DisableLine,
        "disable-next-line" => Action::DisableNextLine,
        _ => return None,
    };
    let rules = rules.split(',').map(str::trim).filter(|rule| !rule.is_empty());
    Some(Directive { action, rules: rules.map(rule_name).collect(), start, end })
}
