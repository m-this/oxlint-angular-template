use oxlint_angular_template_syntax::{
    Allocator, InlineTemplateContent, Span, SyntaxError, Template, inline_templates,
};

use crate::{Config, Context, Diagnostic, Severity, suppression};

/// Reported when a file or a template could not be parsed.
const SYNTAX: &str = "syntax";
/// Reported for a binding or a template that no rule could check.
const UNCHECKED: &str = "unchecked";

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

    /// Lints a template that has no file.
    #[must_use]
    pub fn lint_template(&self, source: &str) -> Vec<Diagnostic> {
        self.lint_template_file("", source)
    }

    /// Lints a template file. Its name, without its directory, matters to some rules.
    #[must_use]
    pub fn lint_template_file(&self, file_name: &str, source: &str) -> Vec<Diagnostic> {
        self.lint(Some(file_name), source)
    }

    fn lint(&self, file_name: Option<&str>, source: &str) -> Vec<Diagnostic> {
        let allocator = Allocator::default();
        let template = match Template::parse(&allocator, source) {
            Ok(template) => template,
            Err(error) => return vec![syntax_diagnostic(&error)],
        };
        let mut diagnostics = Vec::new();
        for configured in &self.config.rules {
            let mut context = Context {
                template: &template,
                file_name,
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
        }));
        diagnostics.sort_by_key(|diagnostic| diagnostic.span.start);
        suppression::apply(&template, &mut diagnostics);
        diagnostics
    }

    /// Lints the templates written in the components of a TypeScript file.
    #[must_use]
    pub fn lint_component(&self, source: &str) -> Vec<Diagnostic> {
        let templates = match inline_templates(source) {
            Ok(templates) => templates,
            Err(error) => return vec![syntax_diagnostic(&error)],
        };
        let mut diagnostics = Vec::new();
        for template in templates {
            match template.content {
                InlineTemplateContent::Verbatim => {
                    let found = self.lint(None, template.span.slice(source));
                    diagnostics.extend(found.into_iter().map(|diagnostic| Diagnostic {
                        span: shift(diagnostic.span, template.span.start),
                        ..diagnostic
                    }));
                }
                InlineTemplateContent::Computed => diagnostics.push(Diagnostic {
                    rule: UNCHECKED,
                    severity: Severity::Warning,
                    message: "This template is not a plain literal, no rule checked it".to_owned(),
                    help: Some("Write it without escape sequences or `${}`"),
                    span: template.span,
                }),
            }
        }
        diagnostics
    }
}

fn syntax_diagnostic(error: &SyntaxError) -> Diagnostic {
    Diagnostic {
        rule: SYNTAX,
        severity: Severity::Error,
        message: error.to_string(),
        help: None,
        span: error.span(),
    }
}

fn shift(span: Span, by: u32) -> Span {
    Span::new(span.start + by, span.end + by)
}

#[cfg(test)]
#[path = "linter_tests.rs"]
mod tests;
