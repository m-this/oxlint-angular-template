//! Lint rules for Angular templates.
//!
//! The rules follow `@angular-eslint/eslint-plugin-template`: same names, options and messages.

mod compiler;
mod config;
mod diagnostic;
mod linter;
mod rule;
mod rules;
mod suppression;

pub use config::{Config, ConfigError};
pub use diagnostic::{Diagnostic, Severity};
pub use linter::Linter;
pub use rule::{Context, Rule};
