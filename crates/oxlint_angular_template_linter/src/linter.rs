use std::{cell::OnceCell, path::Path};

use oxlint_angular_template_syntax::{
    Allocator, ComponentFile, InlineTemplate, Span, SyntaxError, Template, component_file,
};

use crate::{
    Config, Context, Diagnostic, Edit, Fix, LinterOptions, Remedy, Severity, Suggestion,
    TypeScriptContext, compiler, config::ConfiguredRule, rules::REPORTED_PLUGIN, suppression,
};

/// Reported when a file or a template could not be parsed, or the compiler refuses it.
pub(crate) const SYNTAX: &str = "syntax";
/// Reported for a binding or a template that no rule could check.
pub(crate) const UNCHECKED: &str = "unchecked";

/// Reported for a comment that disables nothing.
pub(crate) const UNUSED_DIRECTIVE: &str = "unused-disable-directive";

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
        let file_name = path.file_name().unwrap_or_default().to_string_lossy();
        lint(&self.config.rules_for(path), Some(&file_name), source, &[], &self.config.options)
    }

    /// Lints a TypeScript file, and the templates written in its components.
    #[must_use]
    pub fn lint_component(&self, source: &str) -> Vec<Diagnostic> {
        self.lint_component_at(Path::new(""), source)
    }

    /// Like [`Linter::lint_component`], with the rules the configuration has for its path.
    #[must_use]
    pub fn lint_component_at(&self, path: &Path, source: &str) -> Vec<Diagnostic> {
        let rules = self.config.rules_for(path);
        let options = &self.config.options;
        let is_code_checked = rules.iter().any(|it| it.plugin.is_for_typescript())
            || options.unused_directives.is_some() && options.external_rules.is_some();
        if !is_code_checked && !source.contains("Component") {
            return Vec::new();
        }
        let allocator = Allocator::default();
        let file = match component_file(&allocator, source) {
            Ok(file) => file,
            Err(error) => return vec![syntax_diagnostic(&error)],
        };
        let templates = file.templates.iter();
        let mut diagnostics =
            templates.flat_map(|it| lint_inline_template(&rules, it, options)).collect::<Vec<_>>();
        lint_typescript(&rules, source, &file, &mut diagnostics);
        diagnostics.sort_by_key(|diagnostic| diagnostic.span.start);
        suppression::apply_component(source, &file, &rules, &mut diagnostics, options);
        diagnostics
    }
}

fn lint_typescript(
    rules: &[&ConfiguredRule],
    source: &str,
    file: &ComponentFile<'_>,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let tree = OnceCell::new();
    for configured in rules.iter().filter(|it| it.plugin.is_for_typescript()) {
        configured.rule.check_typescript(&mut TypeScriptContext {
            source,
            file,
            tree: &tree,
            plugin: configured.reported_plugin,
            rule: configured.name,
            severity: configured.severity,
            diagnostics,
        });
    }
}

/// Lints a template that has placeholders in its `holes`. What could be right or wrong
/// depending on their values is not reported.
fn lint(
    rules: &[&ConfiguredRule],
    file_name: Option<&str>,
    source: &str,
    holes: &[Span],
    options: &LinterOptions,
) -> Vec<Diagnostic> {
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
    let rules = rules.iter().filter(|it| !it.plugin.is_for_typescript());
    for configured in rules.filter(|it| holes.is_empty() || it.rule.is_local()) {
        let mut context = Context {
            template: &template,
            file_name,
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
    let refusals = if holes.is_empty() { compiler::check(&template) } else { Vec::new() };
    let mut refused = refusals.iter().filter_map(|it| it.expression).collect::<Vec<_>>();
    refused.sort_unstable_by_key(|span| span.start);
    let is_refused = |span: Span| {
        let before = refused.partition_point(|refused| refused.start <= span.start);
        let last = before.checked_sub(1).and_then(|last| refused.get(last));
        last.is_some_and(|refused| span.end <= refused.end)
    };
    let rejected = template.rejected.iter().copied();
    let rejected = rejected.filter(|span| !has_hole(*span) && !is_refused(*span));
    diagnostics.extend(rejected.map(|span| Diagnostic {
        plugin: REPORTED_PLUGIN,
        rule: UNCHECKED,
        severity: Severity::Warning,
        message: "This expression could not be parsed, no rule checked it".to_owned(),
        help: None,
        span,
        remedy: None,
    }));
    diagnostics.extend(refusals.into_iter().map(|refusal| Diagnostic {
        plugin: REPORTED_PLUGIN,
        rule: SYNTAX,
        severity: Severity::Error,
        message: refusal.message,
        help: None,
        span: refusal.span,
        remedy: None,
    }));
    diagnostics.sort_by_key(|diagnostic| diagnostic.span.start);
    suppression::apply(&template, &mut diagnostics, options, holes.is_empty());
    diagnostics
}

fn lint_inline_template(
    rules: &[&ConfiguredRule],
    template: &InlineTemplate,
    options: &LinterOptions,
) -> Vec<Diagnostic> {
    let Some(source) = template.source() else {
        return vec![Diagnostic {
            plugin: REPORTED_PLUGIN,
            rule: UNCHECKED,
            severity: Severity::Warning,
            message: "This template is not known here, no rule checked it".to_owned(),
            help: Some("Write it as a literal, or as a `const` of this file"),
            span: template.span,
            remedy: None,
        }];
    };
    let hole = template.holes().first();
    let mut diagnostics = lint(rules, None, source, template.holes(), options);
    for diagnostic in &mut diagnostics {
        diagnostic.span = template.source_span(diagnostic.span);
        // Next to an unknown value, nothing tells whether the template can still be read after it
        let remedy = diagnostic.remedy.take().filter(|_| hole.is_none());
        diagnostic.remedy = remedy.and_then(|remedy| inline_remedy(remedy, template));
    }
    if let Some(hole) = hole {
        diagnostics.push(Diagnostic {
            plugin: REPORTED_PLUGIN,
            rule: UNCHECKED,
            severity: Severity::Warning,
            message: "This value is not known here, what may depend on it was not checked"
                .to_owned(),
            help: Some("Only literals and the string `const` of this file are known"),
            span: template.source_span(*hole),
            remedy: None,
        });
    }
    diagnostics
}

fn syntax_diagnostic(error: &SyntaxError) -> Diagnostic {
    Diagnostic {
        plugin: REPORTED_PLUGIN,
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
fn inline_remedy(remedy: Remedy, template: &InlineTemplate) -> Option<Remedy> {
    let in_file = |fix: Fix| {
        let edits = fix.0.into_iter().map(|edit| {
            let (span, delimiter) = template.editable_span(edit.span)?;
            let is_breaking = edit.text.contains(['\\', delimiter])
                || (delimiter == '`' && edit.text.contains("${"))
                || (delimiter != '`' && edit.text.contains(['\n', '\r']));
            (!is_breaking).then_some(Edit { span, ..edit })
        });
        edits.collect::<Option<Vec<_>>>().map(Fix)
    };
    match remedy {
        Remedy::Fix(fix) => in_file(fix).map(Remedy::Fix),
        Remedy::Suggestions(suggestions) => {
            let suggestions = suggestions.into_iter();
            let suggestions = suggestions
                .filter_map(|it| Some(Suggestion { fix: in_file(it.fix)?, ..it }))
                .collect::<Vec<_>>();
            (!suggestions.is_empty()).then_some(Remedy::Suggestions(suggestions))
        }
    }
}

#[cfg(test)]
#[path = "linter_tests.rs"]
mod tests;
