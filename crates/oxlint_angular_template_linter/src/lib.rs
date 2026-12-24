//! Lint rules for Angular templates.
//!
//! The rules follow `@angular-eslint/eslint-plugin-template`: same names, options and messages.

mod compiler;
mod config;
mod diagnostic;
mod fix;
mod linter;
mod rule;
mod rules;
mod suppression;

pub use config::{Config, ConfigError, Level, LinterOptions};
pub use diagnostic::{Diagnostic, Edit, Fix, Remedy, Severity, Suggestion};
pub use fix::{FixKinds, Fixed};
pub use linter::Linter;
pub use rule::{Context, Rule};
