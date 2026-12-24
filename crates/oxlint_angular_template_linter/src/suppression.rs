//! `<!-- eslint-disable-next-line eqeqeq -->` and its variants, in templates and in TypeScript.

use std::collections::BTreeMap;

use oxlint_angular_template_syntax::{ComponentFile, Template, ast::NodeKind};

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
    rules: Vec<RuleName<'a>>,
    start: u32,
    end: u32,
}

#[derive(Clone, Copy, Debug)]
struct RuleName<'a> {
    name: &'a str,
    is_prefixed: bool,
}

/// Where a single-line directive applies, both ends included.
#[derive(Clone, Copy, Debug)]
struct DisabledRange<'d, 'a> {
    start: u32,
    end: u32,
    directive: &'d Directive<'a>,
}

/// Removes the diagnostics that the comments of `template` disable.
///
/// `diagnostics` must be sorted by position.
pub(crate) fn apply(template: &Template<'_>, diagnostics: &mut Vec<Diagnostic>) {
    if diagnostics.is_empty() {
        return;
    }
    let directives = directives(template);
    let lines = disabled_lines(template.source, &directives);
    suppress(&directives, &[lines], diagnostics);
}

/// Removes the diagnostics that the TypeScript comments of `file` disable.
///
/// A rule must have its prefix there: `eqeqeq` alone is the rule for TypeScript code.
/// `diagnostics` must be sorted by position.
pub(crate) fn apply_component(
    source: &str,
    file: &ComponentFile,
    diagnostics: &mut Vec<Diagnostic>,
) {
    if diagnostics.is_empty() {
        return;
    }
    let comments = file.comments.iter().filter_map(|comment| {
        let content = comment.content.slice(source);
        let mut directive = directive(content, comment.span.start, comment.span.end)?;
        let is_for_all = directive.rules.is_empty();
        directive.rules.retain(|rule| rule.is_prefixed);
        (is_for_all || !directive.rules.is_empty()).then_some(directive)
    });
    let directives = comments.collect::<Vec<_>>();
    let lines = disabled_lines(source, &directives);
    let templates = disabled_templates(file, &lines);
    suppress(&directives, &[lines, templates], diagnostics);
}

fn suppress(
    directives: &[Directive<'_>],
    disabled: &[Vec<DisabledRange<'_, '_>>],
    diagnostics: &mut Vec<Diagnostic>,
) {
    if directives.is_empty() {
        return;
    }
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
            exceptions.extend(directive.rules.iter().map(|rule| (rule.name, is_disabled)));
        }
        let is_disabled = exceptions.get(diagnostic.rule).copied().unwrap_or(all_disabled);
        !is_disabled && !disabled.iter().any(|ranges| is_in_range(ranges, diagnostic))
    });
}

/// The lines single-line directives cover, by their start.
fn disabled_lines<'d, 'a>(
    source: &str,
    directives: &'d [Directive<'a>],
) -> Vec<DisabledRange<'d, 'a>> {
    let line_end = |from: u32| {
        let rest = source.get(from as usize..).unwrap_or_default();
        from + u32::try_from(rest.find('\n').unwrap_or(rest.len())).unwrap_or(u32::MAX)
    };
    let line_start = |from: u32| {
        let before = source.get(..from as usize).unwrap_or_default();
        u32::try_from(before.rfind('\n').map_or(0, |at| at + 1)).unwrap_or(u32::MAX)
    };
    let covered = directives.iter().filter_map(|directive| match directive.action {
        Action::DisableLine => Some(DisabledRange {
            start: line_start(directive.start),
            end: line_end(directive.end),
            directive,
        }),
        Action::DisableNextLine => {
            let start = line_end(directive.end) + 1;
            Some(DisabledRange { start, end: line_end(start), directive })
        }
        Action::Disable | Action::Enable => None,
    });
    let mut covered = covered.collect::<Vec<_>>();
    covered.sort_by_key(|range| range.start);
    covered
}

/// The templates that start on a line a `disable-next-line` covers: it applies to all of them, as
/// a template over several lines has no other place for a TypeScript comment.
fn disabled_templates<'d, 'a>(
    file: &ComponentFile,
    lines: &[DisabledRange<'d, 'a>],
) -> Vec<DisabledRange<'d, 'a>> {
    let mut templates = file.templates.iter().map(|it| it.definition).collect::<Vec<_>>();
    templates.sort_unstable_by_key(|span| span.start);
    templates.dedup();
    let disabled = templates.iter().flat_map(|template| {
        let before = lines.partition_point(|line| line.start <= template.start);
        let candidates = lines.get(..before).unwrap_or_default().iter().rev();
        candidates
            .take_while(|line| template.start <= line.end)
            .filter(|line| line.directive.action == Action::DisableNextLine)
            .map(|line| DisabledRange { start: template.start, end: template.end, ..*line })
    });
    disabled.collect()
}

fn is_in_range(ranges: &[DisabledRange<'_, '_>], diagnostic: &Diagnostic) -> bool {
    let at = diagnostic.span.start;
    let before = ranges.partition_point(|range| range.start <= at);
    let candidates = ranges.get(..before).unwrap_or_default().iter().rev();
    candidates.take_while(|range| at <= range.end).any(|DisabledRange { directive, .. }| {
        directive.rules.is_empty() || directive.rules.iter().any(|it| it.name == diagnostic.rule)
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
    let rules = rules.map(|rule| {
        let name = rule_name(rule);
        RuleName { name, is_prefixed: name.len() < rule.len() }
    });
    Some(Directive { action, rules: rules.collect(), start, end })
}
