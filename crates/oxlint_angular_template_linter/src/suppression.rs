//! `<!-- eslint-disable-next-line eqeqeq -->` and its variants, in templates, among the attributes of
//! a start tag too (`// eslint-disable-next-line eqeqeq`), and in TypeScript.

use std::collections::BTreeMap;

use oxlint_angular_template_syntax::{
    ComponentFile, Span, Template,
    ast::{Attribute, AttributeKind, NodeKind, StartTagComment},
};

use crate::{
    Diagnostic, LinterOptions, Severity,
    config::{ConfiguredRule, rule_name},
    linter::{SYNTAX, UNCHECKED, UNUSED_DIRECTIVE},
    rules::{self, REPORTED_PLUGIN},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Action {
    Disable,
    Enable,
    DisableLine,
    DisableNextLine,
    /// `/* eslint eqeqeq: off */`, for the whole file.
    TurnOff,
}

/// Stands for the rules that do not run on TypeScript code here, which cover no diagnostic.
const ELSEWHERE: &str = "";

/// What a comment says about one rule, or about all of them.
#[derive(Debug)]
struct Directive<'a> {
    action: Action,
    /// Every rule without it.
    rule: Option<RuleName<'a>>,
    comment: Span,
    /// `eslint` or `oxlint`.
    linter: &'static str,
}

#[derive(Clone, Copy, Debug)]
struct RuleName<'a> {
    name: &'a str,
    /// The name as written, with its prefix.
    written: &'a str,
    span: Span,
}

impl<'a> RuleName<'a> {
    /// The rule it names in TypeScript code. Without the prefix for templates, it is one of
    /// `enabled` or of another linter.
    fn in_typescript(&self, enabled: &[&ConfiguredRule]) -> &'a str {
        if self.name.len() < self.written.len() {
            return self.name;
        }
        let rule = rules::all().find(|rule| rule.is_named(self.written)).map(|rule| rule.name);
        rule.filter(|name| {
            enabled.iter().any(|it| it.plugin.is_for_typescript() && it.name == *name)
        })
        .unwrap_or(ELSEWHERE)
    }
}

impl<'a> Directive<'a> {
    /// What tells its rule from the others.
    fn rule_key(&self) -> Option<(&'a str, &'a str)> {
        self.rule.map(|it| (it.name, if it.name == ELSEWHERE { it.written } else { "" }))
    }

    fn covers(&self, rule: &str) -> bool {
        self.rule.is_none_or(|it| it.name == rule)
    }
}

/// Where a single-line directive applies, both ends included.
#[derive(Clone, Copy, Debug)]
struct DisabledRange {
    start: u32,
    end: u32,
    directive: usize,
}

/// Removes the diagnostics that the comments of `template` disable, and reports the directives
/// that disable nothing when they have a severity and the whole template `is_known`.
///
/// `diagnostics` must be sorted by position, and stay so.
pub(crate) fn apply(
    template: &Template<'_>,
    diagnostics: &mut Vec<Diagnostic>,
    options: &LinterOptions,
    is_known: bool,
) {
    let unused = options.unused_directives.filter(|_| is_known && is_all_read(diagnostics));
    if diagnostics.is_empty() && unused.is_none() {
        return;
    }
    let directives = directives(template);
    let lines = disabled_lines(template.source, &directives);
    let mut used = suppress(&directives, &[lines], diagnostics);
    if let Some(severity) = unused {
        for (directive, is_used) in directives.iter().zip(&mut used) {
            *is_used |= directive.rule.is_some_and(|rule| options.is_external(rule.written));
        }
        report_unused(&directives, &used, severity, diagnostics);
    }
}

/// [`apply`] for the TypeScript comments of `file`.
///
/// A rule for templates must have its prefix there: `eqeqeq` alone is the rule for TypeScript code.
/// A directive that disables nothing here may be for another linter: one for every rule is only
/// reported when the configuration says there is none, and one for a rule that does not run here
/// when it says that no other linter runs it.
pub(crate) fn apply_component(
    source: &str,
    file: &ComponentFile<'_>,
    rules: &[&ConfiguredRule],
    diagnostics: &mut Vec<Diagnostic>,
    options: &LinterOptions,
) {
    let unused = options.unused_directives.filter(|_| is_all_read(diagnostics));
    if diagnostics.is_empty() && unused.is_none() {
        return;
    }
    let mut directives = Vec::new();
    for comment in &file.comments {
        let content = comment.content.slice(source);
        read(content, comment.content.start, comment.span, &mut directives);
    }
    for rule in directives.iter_mut().filter_map(|directive| directive.rule.as_mut()) {
        rule.name = rule.in_typescript(rules);
    }
    let lines = disabled_lines(source, &directives);
    let templates = disabled_templates(file, &directives, &lines);
    let mut used = suppress(&directives, &[lines, templates], diagnostics);
    if let Some(severity) = unused {
        for (directive, is_used) in directives.iter().zip(&mut used) {
            *is_used |= match (directive.rule, &options.external_rules) {
                (None, external) => external.as_ref().is_none_or(|rules| !rules.is_empty()),
                (Some(rule), None) => rule.name == ELSEWHERE,
                (Some(rule), Some(_)) => options.is_external(rule.written),
            };
        }
        report_unused(&directives, &used, severity, diagnostics);
    }
}

/// Whether rules could find all they look for: a directive may be for what they missed.
fn is_all_read(diagnostics: &[Diagnostic]) -> bool {
    diagnostics.iter().all(|diagnostic| !matches!(diagnostic.rule, SYNTAX | UNCHECKED))
}

/// Removes what `directives` disable, and tells which of them were of use. As in ESLint, it is the
/// last one that covers a diagnostic, and a block goes before a line.
fn suppress(
    directives: &[Directive<'_>],
    disabled: &[Vec<DisabledRange>],
    diagnostics: &mut Vec<Diagnostic>,
) -> Vec<bool> {
    let is_off = |it: &Directive<'_>| it.action == Action::TurnOff;
    let mut used = directives.iter().map(is_off).collect::<Vec<_>>();
    if directives.is_empty() {
        return used;
    }
    diagnostics.retain(|diagnostic| {
        !directives.iter().any(|directive| is_off(directive) && directive.covers(diagnostic.rule))
    });
    let mut blocks = directives
        .iter()
        .enumerate()
        .filter(|(_, directive)| matches!(directive.action, Action::Disable | Action::Enable))
        .peekable();
    // The directives that disable every rule and each rule
    let mut for_all = None;
    let mut for_rule = BTreeMap::new();
    diagnostics.retain(|diagnostic| {
        let at = diagnostic.span.start;
        while let Some((index, directive)) = blocks.next_if(|(_, it)| it.comment.start <= at) {
            let disabling = (directive.action == Action::Disable).then_some(index);
            if let Some(rule) = directive.rule {
                for_rule.insert(rule.name, disabling);
            } else {
                for_all = disabling;
                for_rule.clear();
            }
        }
        let block = for_rule.get(diagnostic.rule).copied().unwrap_or(for_all);
        let line = || disabled.iter().find_map(|it| disabling(directives, it, diagnostic));
        let directive = block.or_else(line);
        if let Some(used) = directive.and_then(|index| used.get_mut(index)) {
            *used = true;
        }
        directive.is_none()
    });
    mark_used_enables(directives, &mut used);
    used
}

/// Marks each `enable` that ends a `disable`.
fn mark_used_enables(directives: &[Directive<'_>], used: &mut [bool]) {
    // The next `enable` for each rule, and for all of them under `None`
    let mut enables = BTreeMap::new();
    let mut ending = Vec::new();
    for (index, directive) in directives.iter().enumerate().rev() {
        let rule = directive.rule_key();
        match (directive.action, rule) {
            (Action::Enable, None) => {
                enables.clear();
                enables.insert(None, index);
            }
            (Action::Enable, Some(_)) => {
                enables.insert(rule, index);
            }
            (Action::Disable, None) => ending.extend(std::mem::take(&mut enables).into_values()),
            (Action::Disable, Some(_)) => {
                ending.extend(enables.get(&rule).or_else(|| enables.get(&None)));
            }
            (Action::DisableLine | Action::DisableNextLine | Action::TurnOff, _) => {}
        }
    }
    for index in ending {
        if let Some(used) = used.get_mut(index) {
            *used = true;
        }
    }
}

/// Reports each comment that is of no use, or its rules that are not.
fn report_unused(
    directives: &[Directive<'_>],
    used: &[bool],
    severity: Severity,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let entries = directives.iter().zip(used).collect::<Vec<_>>();
    for entries in entries.chunk_by(|(a, _), (b, _)| a.comment == b.comment) {
        let unused = entries.iter().filter(|(_, is_used)| !**is_used).map(|(it, _)| *it);
        let unused = unused.collect::<Vec<_>>();
        let Some(first) = unused.first() else { continue };
        if unused.len() == entries.len() {
            diagnostics.push(unused_directive(first.comment, &unused, severity));
        } else {
            diagnostics.extend(unused.iter().filter_map(|directive| {
                Some(unused_directive(directive.rule?.span, &[directive], severity))
            }));
        }
    }
    diagnostics.sort_by_key(|diagnostic| diagnostic.span.start);
}

/// ESLint's message for directives of the same comment.
fn unused_directive(span: Span, unused: &[&Directive<'_>], severity: Severity) -> Diagnostic {
    let rules = unused.iter().filter_map(|directive| directive.rule);
    let rules = rules.map(|rule| format!("'{}'", rule.written)).collect::<Vec<_>>();
    let rules = match rules.as_slice() {
        [others @ .., last] if others.len() > 1 => format!("{}, or {last}", others.join(", ")),
        rules => rules.join(" or "),
    };
    let linter = unused.first().map_or("eslint", |directive| directive.linter);
    let is_enable = unused.first().is_some_and(|directive| directive.action == Action::Enable);
    let message = match (is_enable, rules.is_empty()) {
        (false, true) => {
            format!("Unused {linter}-disable directive (no problems were reported).")
        }
        (false, false) => {
            format!("Unused {linter}-disable directive (no problems were reported from {rules}).")
        }
        (true, true) => format!(
            "Unused {linter}-enable directive (no matching {linter}-disable directives were found)."
        ),
        (true, false) => format!(
            "Unused {linter}-enable directive (no matching {linter}-disable directives were found for {rules})."
        ),
    };
    Diagnostic {
        plugin: REPORTED_PLUGIN,
        rule: UNUSED_DIRECTIVE,
        severity,
        message,
        help: Some("Delete what disables nothing"),
        span,
        remedy: None,
    }
}

/// The lines single-line directives cover, by their start.
fn disabled_lines(source: &str, directives: &[Directive<'_>]) -> Vec<DisabledRange> {
    let line_end = |from: u32| {
        let rest = source.get(from as usize..).unwrap_or_default();
        from + u32::try_from(rest.find('\n').unwrap_or(rest.len())).unwrap_or(u32::MAX)
    };
    let line_start = |from: u32| {
        let before = source.get(..from as usize).unwrap_or_default();
        u32::try_from(before.rfind('\n').map_or(0, |at| at + 1)).unwrap_or(u32::MAX)
    };
    let directives = directives.iter().enumerate();
    let covered = directives.filter_map(|(index, directive)| match directive.action {
        Action::DisableLine => Some(DisabledRange {
            start: line_start(directive.comment.start),
            end: line_end(directive.comment.end),
            directive: index,
        }),
        Action::DisableNextLine => {
            let start = line_end(directive.comment.end) + 1;
            Some(DisabledRange { start, end: line_end(start), directive: index })
        }
        Action::Disable | Action::Enable | Action::TurnOff => None,
    });
    let mut covered = covered.collect::<Vec<_>>();
    covered.sort_by_key(|range| range.start);
    covered
}

/// The templates that start on a line a `disable-next-line` covers: it applies to all of them, as
/// a template over several lines has no other place for a TypeScript comment.
fn disabled_templates(
    file: &ComponentFile<'_>,
    directives: &[Directive<'_>],
    lines: &[DisabledRange],
) -> Vec<DisabledRange> {
    let covers_next_line = |line: &&DisabledRange| {
        let directive = directives.get(line.directive);
        directive.is_some_and(|directive| directive.action == Action::DisableNextLine)
    };
    let mut templates = file.templates.iter().map(|it| it.definition).collect::<Vec<_>>();
    templates.sort_unstable_by_key(|span| span.start);
    templates.dedup();
    let disabled = templates.iter().flat_map(|template| {
        let before = lines.partition_point(|line| line.start <= template.start);
        let candidates = lines.get(..before).unwrap_or_default().iter().rev();
        candidates
            .take_while(|line| template.start <= line.end)
            .filter(covers_next_line)
            .map(|line| DisabledRange { start: template.start, end: template.end, ..*line })
    });
    disabled.collect()
}

/// The last directive of `ranges` that covers a diagnostic.
fn disabling(
    directives: &[Directive<'_>],
    ranges: &[DisabledRange],
    diagnostic: &Diagnostic,
) -> Option<usize> {
    let at = diagnostic.span.start;
    let before = ranges.partition_point(|range| range.start <= at);
    let candidates = ranges.get(..before).unwrap_or_default().iter().rev();
    let mut directives_at =
        candidates.take_while(|range| at <= range.end).map(|range| range.directive);
    directives_at.find(|index| directives.get(*index).is_some_and(|it| it.covers(diagnostic.rule)))
}

fn directives<'a>(template: &Template<'a>) -> Vec<Directive<'a>> {
    let mut directives = Vec::new();
    for node in &template.root.nodes {
        match &node.kind {
            NodeKind::Comment(comment) if !comment.bogus => {
                let content = comment.content.slice(template.source);
                read(content, comment.content.start, node.span, &mut directives);
            }
            NodeKind::Element(element) => {
                for attribute in &element.attributes {
                    if let Some(content) = start_tag_comment(attribute) {
                        let text = content.slice(template.source);
                        read(text, content.start, attribute.name, &mut directives);
                    }
                }
            }
            _ => {}
        }
    }
    directives
}

/// The content of a `//` or `/* */` comment among the attributes, which its name is all of.
fn start_tag_comment(attribute: &Attribute<'_>) -> Option<Span> {
    let AttributeKind::StartTagComment(kind) = attribute.kind else { return None };
    let end_length = match kind {
        StartTagComment::Line => 0,
        StartTagComment::Block => 2,
    };
    Some(Span::new(attribute.name.start + 2, attribute.name.end - end_length))
}

/// Reads the directives of a comment, whose `content` starts at `start`.
fn read<'a>(content: &'a str, start: u32, comment: Span, directives: &mut Vec<Directive<'a>>) {
    // What follows `--` explains the directive
    let text = content.split(" --").next().unwrap_or_default().trim();
    // As in ESLint, not in a `//` comment, which ends with its content
    let is_block = start + offset(content.len()) < comment.end;
    let settings = text.strip_prefix("eslint").filter(|it| it.starts_with(char::is_whitespace));
    if let Some(settings) = settings.filter(|_| is_block) {
        directives.extend(rules_off(settings).map(|written| {
            let rule = Some(RuleName { name: rule_name(written), written, span: comment });
            Directive { action: Action::TurnOff, rule, comment, linter: "eslint" }
        }));
        return;
    }
    let named = ["eslint", "oxlint"]
        .into_iter()
        .find_map(|linter| Some((linter, text.strip_prefix(linter)?.strip_prefix('-')?)));
    let Some((linter, text)) = named else { return };
    let (keyword, rules) = text.split_once(char::is_whitespace).unwrap_or((text, ""));
    let action = match keyword {
        "disable" => Action::Disable,
        "enable" => Action::Enable,
        "disable-line" => Action::DisableLine,
        "disable-next-line" => Action::DisableNextLine,
        _ => return,
    };
    let before = directives.len();
    // `rules` is the end of the text, whatever is after it
    let mut at = content.find(text).unwrap_or_default() + text.len() - rules.len();
    for item in rules.split(',') {
        let written = item.trim();
        let name_start = start + offset(at + item.len() - item.trim_start().len());
        at += item.len() + 1;
        if !written.is_empty() {
            let span = Span::new(name_start, name_start + offset(written.len()));
            let rule = Some(RuleName { name: rule_name(written), written, span });
            directives.push(Directive { action, rule, comment, linter });
        }
    }
    if directives.len() == before {
        directives.push(Directive { action, rule: None, comment, linter });
    }
}

/// The rules that settings such as `eqeqeq: off, "max-len": ["off", 80]` turn off.
fn rules_off(settings: &str) -> impl Iterator<Item = &str> {
    settings.split(',').filter_map(|setting| {
        let (rule, level) = setting.split_once(':')?;
        let is_around = |it: char| it.is_whitespace() || matches!(it, '"' | '\'' | '[' | ']');
        matches!(level.trim_matches(is_around), "off" | "0").then(|| rule.trim_matches(is_around))
    })
}

/// Sources are at most [`oxlint_angular_template_syntax::limits::SOURCE_BYTES_MAX`] long, which fits.
fn offset(bytes: usize) -> u32 {
    u32::try_from(bytes).unwrap_or(u32::MAX)
}
