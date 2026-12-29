use oxlint_angular_template_syntax::Span;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Severity {
    Warning,
    Error,
}

/// A problem in a file, at `span` of that file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Diagnostic {
    /// What reports write before the rule, as in `plugin(rule)`.
    pub plugin: &'static str,
    pub rule: &'static str,
    pub severity: Severity,
    pub message: String,
    pub help: Option<&'static str>,
    pub span: Span,
    pub remedy: Option<Remedy>,
}

/// How to change the file so that a diagnostic goes away.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Remedy {
    /// Keeps the meaning of the template.
    Fix(Fix),
    /// May change it: someone has to choose.
    Suggestions(Vec<Suggestion>),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Suggestion {
    pub message: &'static str,
    pub fix: Fix,
}

/// Edits made together, in the order of the file, without overlap.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fix(pub Vec<Edit>);

/// `text` in place of `span`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Edit {
    pub span: Span,
    pub text: String,
}

impl Edit {
    #[must_use]
    pub fn new(span: Span, text: impl Into<String>) -> Self {
        Self { span, text: text.into() }
    }
}

impl Fix {
    #[must_use]
    pub fn replace(span: Span, text: impl Into<String>) -> Self {
        Self(vec![Edit::new(span, text)])
    }
}
