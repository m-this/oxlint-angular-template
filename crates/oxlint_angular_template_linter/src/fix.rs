//! Applies fixes, as ESLint does.

use std::path::Path;

use crate::{Diagnostic, Linter, Remedy, linter};

/// How many times a file is linted again after its fixes, since fixes that overlap wait for the
/// next pass. ESLint has the same limit.
const PASSES_MAX: usize = 10;

/// Which changes to make.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FixKinds {
    /// The fixes that keep the meaning of the template.
    pub fixes: bool,
    /// The suggestions of the diagnostics that have only one: several are a choice to make.
    pub suggestions: bool,
}

/// A file after its fixes.
#[derive(Debug)]
pub struct Fixed {
    pub source: String,
    /// What is still wrong in `source`.
    pub diagnostics: Vec<Diagnostic>,
}

impl Linter {
    /// [`Linter::lint_template_at`], then the fixes of what it found.
    #[must_use]
    pub fn fix_template_at(&self, path: &Path, source: String, kinds: FixKinds) -> Fixed {
        fix(source, kinds, |source| self.lint_template_at(path, source))
    }

    /// [`Linter::lint_component_at`], then the fixes of what it found.
    #[must_use]
    pub fn fix_component_at(&self, path: &Path, source: String, kinds: FixKinds) -> Fixed {
        fix(source, kinds, |source| self.lint_component_at(path, source))
    }
}

fn fix(source: String, kinds: FixKinds, lint: impl Fn(&str) -> Vec<Diagnostic>) -> Fixed {
    let mut fixed = Fixed { diagnostics: lint(&source), source };
    for _ in 0..PASSES_MAX {
        let Some(source) = apply(&fixed.source, &fixed.diagnostics, kinds) else { break };
        let diagnostics = lint(&source);
        // A fix must never leave something that cannot be read.
        if unreadable(&diagnostics) > unreadable(&fixed.diagnostics) {
            break;
        }
        fixed = Fixed { source, diagnostics };
    }
    fixed
}

fn unreadable(diagnostics: &[Diagnostic]) -> usize {
    let unread = [linter::SYNTAX, linter::UNCHECKED];
    diagnostics.iter().filter(|diagnostic| unread.contains(&diagnostic.rule)).count()
}

/// `source` with the fixes that do not overlap or touch, or `None` without any.
fn apply(source: &str, diagnostics: &[Diagnostic], kinds: FixKinds) -> Option<String> {
    let mut fixes = diagnostics
        .iter()
        .filter_map(|diagnostic| match diagnostic.remedy.as_ref()? {
            Remedy::Fix(fix) => kinds.fixes.then_some(fix),
            Remedy::Suggestions(suggestions) => match suggestions.as_slice() {
                [only] => kinds.suggestions.then_some(&only.fix),
                _ => None,
            },
        })
        .filter_map(|fix| Some((fix.0.first()?.span.start, fix.0.last()?.span.end, fix)))
        .collect::<Vec<_>>();
    fixes.sort_by_key(|&(start, end, _)| (start, end));

    let mut output = String::with_capacity(source.len());
    let mut copied = 0;
    let mut last_end = None;
    for (start, end, fix) in fixes {
        if last_end.is_some_and(|last_end| start <= last_end) {
            continue;
        }
        for edit in &fix.0 {
            output.push_str(source.get(copied..edit.span.start as usize)?);
            output.push_str(&edit.text);
            copied = edit.span.end as usize;
        }
        last_end = Some(end);
    }
    last_end?;
    output.push_str(source.get(copied..)?);
    (output != source).then_some(output)
}
