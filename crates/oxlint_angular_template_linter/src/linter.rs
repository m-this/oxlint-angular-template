use std::path::Path;

use oxlint_angular_template_syntax::{
    Allocator, InlineTemplateContent, Span, SyntaxError, Template, inline_templates,
};

use crate::{
    Config, Context, Diagnostic, Edit, Fix, Remedy, Severity, Suggestion, config::ConfiguredRule,
    suppression,
};

/// Reported when a file or a template could not be parsed.
pub(crate) const SYNTAX: &str = "syntax";
/// Reported for a binding or a template that no rule could check.
pub(crate) const UNCHECKED: &str = "unchecked";

/// Runs the configured rules on files.
///
/// Linting recurses on nested code: call it from a thread with a stack of
/// [`oxlint_angular_template_syntax::limits::STACK_BYTES_MIN`].
#[derive(Debug)]
pub struct Linter {
    config: Config,
}

impl Linter {
    #[must_use]
    pub fn new(config: Config) -> Self {
        Self { config }
    }

    #[must_use]
    pub fn rules_count(&self) -> usize {
        self.config.rules_count()
    }

    /// Whether `ignorePatterns` leaves a file out.
    #[must_use]
    pub fn is_ignored(&self, path: &Path) -> bool {
        self.config.is_ignored(path)
    }

    /// Lints a template file that no override matches by its path.
    #[must_use]
    pub fn lint_template(&self, source: &str) -> Vec<Diagnostic> {
        self.lint_template_at(Path::new(""), source)
    }

    /// Lints a template file, with the rules the configuration has for its path.
    #[must_use]
    pub fn lint_template_at(&self, path: &Path, source: &str) -> Vec<Diagnostic> {
        lint_with(&self.config.rules_for(path), source)
    }

    /// Lints the templates written in the components of a TypeScript file.
    #[must_use]
    pub fn lint_component(&self, source: &str) -> Vec<Diagnostic> {
        self.lint_component_at(Path::new(""), source)
    }

    /// Like [`Linter::lint_component`], with the rules the configuration has for its path.
    #[must_use]
    pub fn lint_component_at(&self, path: &Path, source: &str) -> Vec<Diagnostic> {
        let rules = self.config.rules_for(path);
        let templates = match inline_templates(source) {
            Ok(templates) => templates,
            Err(error) => return vec![syntax_diagnostic(&error)],
        };
        let mut diagnostics = Vec::new();
        for template in templates {
            match template.content {
                InlineTemplateContent::Verbatim => {
                    let delimiter = template.span.start.checked_sub(1);
                    let delimiter = delimiter.and_then(|at| source.as_bytes().get(at as usize));
                    let found = lint_with(&rules, template.span.slice(source));
                    diagnostics.extend(found.into_iter().map(|diagnostic| Diagnostic {
                        span: shift(diagnostic.span, template.span.start),
                        remedy: diagnostic.remedy.and_then(|remedy| {
                            inline_remedy(remedy, template.span.start, delimiter)
                        }),
                        ..diagnostic
                    }));
                }
                InlineTemplateContent::Computed => diagnostics.push(Diagnostic {
                    rule: UNCHECKED,
                    severity: Severity::Warning,
                    message: "This template is not a plain literal, no rule checked it".to_owned(),
                    help: Some("Write it without escape sequences or `${}`"),
                    span: template.span,
                    remedy: None,
                }),
            }
        }
        diagnostics
    }
}

fn lint_with(rules: &[&ConfiguredRule], source: &str) -> Vec<Diagnostic> {
    let allocator = Allocator::default();
    let template = match Template::parse(&allocator, source) {
        Ok(template) => template,
        Err(error) => return vec![syntax_diagnostic(&error)],
    };
    let mut diagnostics = Vec::new();
    for configured in rules {
        let mut context = Context {
            template: &template,
            rule: configured.name,
            severity: configured.severity,
            diagnostics: &mut diagnostics,
        };
        configured.rule.check_template(&mut context);
        for element in template.elements() {
            configured.rule.check_element(element, &mut context);
        }
        for code in &template.codes {
            configured.rule.check_code(code, &mut context);
        }
    }
    diagnostics.extend(template.rejected.iter().map(|&span| Diagnostic {
        rule: UNCHECKED,
        severity: Severity::Warning,
        message: "This expression could not be parsed, no rule checked it".to_owned(),
        help: None,
        span,
        remedy: None,
    }));
    diagnostics.sort_by_key(|diagnostic| diagnostic.span.start);
    suppression::apply(&template, &mut diagnostics);
    diagnostics
}

fn syntax_diagnostic(error: &SyntaxError) -> Diagnostic {
    Diagnostic {
        rule: SYNTAX,
        severity: Severity::Error,
        message: error.to_string(),
        help: None,
        span: error.span(),
        remedy: None,
    }
}

/// The remedy of an inline template in its file, without the changes that would break the literal
/// it is in.
fn inline_remedy(remedy: Remedy, by: u32, delimiter: Option<&u8>) -> Option<Remedy> {
    let delimiter = char::from(*delimiter?);
    let shifted = |fix: Fix| {
        let breaks = |text: &str| {
            text.contains(['\\', delimiter])
                || (delimiter == '`' && text.contains("${"))
                || (delimiter != '`' && text.contains(['\n', '\r']))
        };
        if fix.0.iter().any(|edit| breaks(&edit.text)) {
            return None;
        }
        let edits = fix.0.into_iter();
        Some(Fix(edits.map(|edit| Edit { span: shift(edit.span, by), ..edit }).collect()))
    };
    match remedy {
        Remedy::Fix(fix) => shifted(fix).map(Remedy::Fix),
        Remedy::Suggestions(suggestions) => {
            let suggestions = suggestions.into_iter();
            let suggestions = suggestions
                .filter_map(|it| Some(Suggestion { fix: shifted(it.fix)?, ..it }))
                .collect::<Vec<_>>();
            (!suggestions.is_empty()).then_some(Remedy::Suggestions(suggestions))
        }
    }
}

fn shift(span: Span, by: u32) -> Span {
    Span::new(span.start + by, span.end + by)
}

#[cfg(test)]
#[path = "linter_tests.rs"]
mod tests;
