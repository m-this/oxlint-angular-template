use std::{cell::OnceCell, fmt::Debug};

use oxlint_angular_template_syntax::{
    Code, ComponentFile, Span, Template, TypeScriptComment, ast::Element,
};

use crate::{Diagnostic, Fix, Remedy, Severity, Suggestion, rules::Tree};

/// A lint rule, called on each part of a template it has a hook for, or on a TypeScript file.
pub trait Rule: Debug + Send + Sync {
    /// Whether what [`Rule::check_element`] reports depends on nothing but the start tag, and what
    /// [`Rule::check_code`] reports on nothing but the code. The other rules do not run on inline
    /// templates with a `${}` whose value is not known.
    fn is_local(&self) -> bool {
        false
    }

    /// Whether it checks a template written in TypeScript apart from the code around it.
    fn is_for_inline_templates(&self) -> bool {
        true
    }

    fn check_template(&self, _context: &mut Context<'_, '_>) {}

    fn check_element<'a>(&self, _element: &Element<'a>, _context: &mut Context<'_, 'a>) {}

    fn check_code<'a>(&self, _code: &Code<'a>, _context: &mut Context<'_, 'a>) {}

    fn check_typescript(&self, _context: &mut TypeScriptContext<'_>) {}
}

/// The TypeScript file a rule checks, and where it reports.
#[derive(Debug)]
pub struct TypeScriptContext<'f> {
    pub source: &'f str,
    pub(crate) file: &'f ComponentFile<'f>,
    /// Made for the first rule that needs it.
    pub(crate) tree: &'f OnceCell<Tree>,
    pub(crate) rule: &'static str,
    pub(crate) severity: Severity,
    pub(crate) diagnostics: &'f mut Vec<Diagnostic>,
}

impl<'f> TypeScriptContext<'f> {
    #[must_use]
    pub fn text(&self, span: Span) -> &'f str {
        span.slice(self.source)
    }

    pub(crate) fn comments(&self) -> &'f [TypeScriptComment] {
        &self.file.comments
    }

    pub(crate) fn tree(&self) -> &'f Tree {
        self.tree.get_or_init(|| Tree::from_estree(&self.file.estree_json()))
    }

    pub fn report(&mut self, span: Span, message: impl Into<String>) {
        self.report_with(span, message.into(), None);
    }

    /// [`TypeScriptContext::report`] with a way to make it right.
    pub fn report_with(&mut self, span: Span, message: String, remedy: Option<Remedy>) {
        self.diagnostics.push(Diagnostic {
            rule: self.rule,
            severity: self.severity,
            message,
            help: None,
            span,
            remedy,
        });
    }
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
