//! Angular templates parsed into markup and TypeScript expressions.
//!
//! The markup comes from `oxc-htmlish-parser`, the parser behind oxfmt. It leaves the code of
//! bindings as spans; this crate splits the pipes off, parses what is left with `oxc_parser`,
//! and maps every position back to the template.
//!
//! The parsers recurse on nested code. The limits in [`limits`] bound that recursion for a
//! stack of [`limits::STACK_BYTES_MIN`], which callers must provide.

mod code;
mod component;
mod error;
mod expression;
pub mod limits;
mod pipes;
mod rewrite;
mod source_text;
mod static_text;
mod template;

pub use code::{Code, Pipe, Pipeline};
pub use component::{ComponentFile, InlineTemplate, TypeScriptComment, component_file};
pub use error::SyntaxError;
pub use expression::{ExpressionError, ExpressionKind, check_expression};
pub use oxc_allocator::Allocator;
pub use oxc_htmlish_parser::{Span, ast};
pub use template::{MessageCode, Template};
