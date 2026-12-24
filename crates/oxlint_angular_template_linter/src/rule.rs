use std::fmt::Debug;

use oxlint_angular_template_syntax::{Code, Span, Template, ast::Element};

use crate::{Diagnostic, Fix, Remedy, Severity, Suggestion};

/// A lint rule, called on each part of a template it has a hook for.
pub trait Rule: Debug + Send + Sync {
    /// Whether what [`Rule::check_element`] reports depends on nothing but the start tag, and what
    /// [`Rule::check_code`] reports on nothing but the code. The other rules do not run on inline
    /// templates with a `${}` whose value is not known.
    fn is_local(&self) -> bool {
        false
    }

    fn check_template(&self, _context: &mut Context<'_, '_>) {}

    fn check_element<'a>(&self, _element: &Element<'a>, _context: &mut Context<'_, 'a>) {}

    fn check_code<'a>(&self, _code: &Code<'a>, _context: &mut Context<'_, 'a>) {}
}

/// The template a rule checks, and where it reports.
#[derive(Debug)]
pub struct Context<'t, 'a> {
    pub template: &'t Template<'a>,
    /// Without its directory. `None` for the template of a component.
    pub file_name: Option<&'t str>,
    pub(crate) rule: &'static str,
    pub(crate) severity: Severity,
    pub(crate) diagnostics: &'t mut Vec<Diagnostic>,
}

impl<'a> Context<'_, 'a> {
    #[must_use]
    pub fn text(&self, span: Span) -> &'a str {
        span.slice(self.template.source)
    }

    pub fn report(&mut self, span: Span, message: impl Into<String>, help: &'static str) {
        self.report_with(span, message.into(), help, None);
    }

    /// [`Context::report`] with a fix that keeps the meaning of the template.
    pub fn report_fix(
        &mut self,
        span: Span,
        message: impl Into<String>,
        help: &'static str,
        fix: Option<Fix>,
    ) {
        self.report_with(span, message.into(), help, fix.map(Remedy::Fix));
    }

    /// [`Context::report`] with changes that may alter what the template does.
    pub fn report_suggestions(
        &mut self,
        span: Span,
        message: impl Into<String>,
        help: &'static str,
        suggestions: Vec<Suggestion>,
    ) {
        let remedy = (!suggestions.is_empty()).then_some(Remedy::Suggestions(suggestions));
        self.report_with(span, message.into(), help, remedy);
    }

    fn report_with(
        &mut self,
        span: Span,
        message: String,
        help: &'static str,
        remedy: Option<Remedy>,
    ) {
        self.diagnostics.push(Diagnostic {
            rule: self.rule,
            severity: self.severity,
            message,
            help: Some(help),
            span,
            remedy,
        });
    }
}
