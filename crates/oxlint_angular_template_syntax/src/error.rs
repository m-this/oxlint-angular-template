use thiserror::Error;

use crate::{
    Span,
    limits::{NESTING_DEPTH_MAX, SOURCE_BYTES_MAX},
};

/// Why a source could not be read.
#[derive(Clone, Debug, Error, PartialEq, Eq)]
pub enum SyntaxError {
    #[error("the source is {bytes} bytes long, the limit is {SOURCE_BYTES_MAX}")]
    SourceTooLong { bytes: usize },
    #[error("brackets are nested more than {NESTING_DEPTH_MAX} levels deep")]
    NestingTooDeep,
    #[error("{message}")]
    Template { message: String, span: Span },
    #[error("{message}")]
    TypeScript { message: String, span: Span },
}

impl SyntaxError {
    /// Where the error is; the start of the source for a limit.
    #[must_use]
    pub fn span(&self) -> Span {
        match self {
            Self::SourceTooLong { .. } | Self::NestingTooDeep => Span::empty(0),
            Self::Template { span, .. } | Self::TypeScript { span, .. } => *span,
        }
    }
}
