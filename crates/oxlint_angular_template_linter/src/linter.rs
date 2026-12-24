use oxlint_angular_template_syntax::{
    Allocator, InlineTemplate, Span, SyntaxError, Template, component_file,
};

use crate::{Config, Context, Diagnostic, Severity, compiler, suppression};

/// Reported when a file or a template could not be parsed, or the compiler refuses it.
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

    /// Lints a template file.
    #[must_use]
    pub fn lint_template(&self, source: &str) -> Vec<Diagnostic> {
        self.lint(source, &[])
    }

    /// Lints a template that has placeholders in its `holes`. What could be right or wrong
    /// depending on their values is not reported.
    fn lint(&self, source: &str, holes: &[Span]) -> Vec<Diagnostic> {
        let has_hole = |span: Span| {
            let first = holes.partition_point(|hole| hole.end <= span.start);
            holes.get(first).is_some_and(|hole| hole.start < span.end)
        };
        let allocator = Allocator::default();
        let template = match Template::parse(&allocator, source) {
            Ok(template) => template,
            Err(error) if holes.is_empty() => return vec![syntax_diagnostic(&error)],
            // A value may close what is open around it
            Err(_) => return Vec::new(),
        };
        let mut diagnostics = Vec::new();
        let rules = self.config.rules.iter();
        for configured in rules.filter(|it| holes.is_empty() || it.rule.is_local()) {
            let mut context = Context {
                template: &template,
                rule: configured.name,
                severity: configured.severity,
                diagnostics: &mut diagnostics,
            };
            configured.rule.check_template(&mut context);
            for element in template.elements().filter(|element| !has_hole(element.start_tag)) {
                configured.rule.check_element(element, &mut context);
            }
            for code in template.codes.iter().filter(|code| !has_hole(code.span)) {
                configured.rule.check_code(code, &mut context);
            }
        }
        let rejected = template.rejected.iter().filter(|span| !has_hole(**span));
        diagnostics.extend(rejected.map(|&span| Diagnostic {
            rule: UNCHECKED,
            severity: Severity::Warning,
            message: "This expression could not be parsed, no rule checked it".to_owned(),
            help: None,
            span,
        }));
        if holes.is_empty() {
            let refusals = compiler::check(&template).into_iter();
            diagnostics.extend(refusals.map(|refusal| Diagnostic {
                rule: SYNTAX,
                severity: Severity::Error,
                message: refusal.message,
                help: None,
                span: refusal.span,
            }));
        }
        diagnostics.sort_by_key(|diagnostic| diagnostic.span.start);
        suppression::apply(&template, &mut diagnostics);
        diagnostics
    }

    /// Lints the templates written in the components of a TypeScript file.
    #[must_use]
    pub fn lint_component(&self, source: &str) -> Vec<Diagnostic> {
        let file = match component_file(source) {
            Ok(file) => file,
            Err(error) => return vec![syntax_diagnostic(&error)],
        };
        let templates = file.templates.iter();
        let mut diagnostics =
            templates.flat_map(|it| self.lint_inline_template(it)).collect::<Vec<_>>();
        diagnostics.sort_by_key(|diagnostic| diagnostic.span.start);
        suppression::apply_component(source, &file, &mut diagnostics);
        diagnostics
    }

    fn lint_inline_template(&self, template: &InlineTemplate) -> Vec<Diagnostic> {
        let Some(source) = template.source() else {
            return vec![Diagnostic {
                rule: UNCHECKED,
                severity: Severity::Warning,
                message: "This template is not known here, no rule checked it".to_owned(),
                help: Some("Write it as a literal, or as a `const` of this file"),
                span: template.span,
            }];
        };
        let mut diagnostics = self.lint(source, template.holes());
        for diagnostic in &mut diagnostics {
            diagnostic.span = template.source_span(diagnostic.span);
        }
        if let Some(hole) = template.holes().first() {
            diagnostics.push(Diagnostic {
                rule: UNCHECKED,
                severity: Severity::Warning,
                message: "This value is not known here, what may depend on it was not checked"
                    .to_owned(),
                help: Some("Only literals and the string `const` of this file are known"),
                span: template.source_span(*hole),
            });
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

#[cfg(test)]
#[path = "linter_tests.rs"]
mod tests;
