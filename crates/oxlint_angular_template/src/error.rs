use std::{io, path::PathBuf};

use oxlint_angular_template_linter::ConfigError;
use thiserror::Error;

#[derive(Debug, Error)]
pub(crate) enum CliError {
    #[error("{0} (see --help)")]
    Arguments(#[from] lexopt::Error),
    #[error("{path}: {source}", path = path.display())]
    Config { path: PathBuf, source: ConfigError },
    #[error("{path}: {source}", path = path.display())]
    Read { path: PathBuf, source: io::Error },
    #[error("cannot write {path}: {source}", path = path.display())]
    Write { path: PathBuf, source: io::Error },
    #[error("{path}: the file is larger than {bytes_max} bytes", path = path.display())]
    FileTooLarge { path: PathBuf, bytes_max: usize },
    #[error("cannot list the files: {0}")]
    Walk(#[from] ignore::Error),
    #[error(transparent)]
    Io(#[from] io::Error),
    #[error("cannot render the report: {0}")]
    Render(#[from] std::fmt::Error),
    #[error("a worker thread panicked, this is a bug")]
    Worker,
    #[error("cannot lint {path}: a rule panicked, this is a bug", path = .0.display())]
    Rule(PathBuf),
    #[error("language server: {0}")]
    Protocol(#[from] lsp_server::ProtocolError),
    #[error("language server: {0}")]
    Json(#[from] serde_json::Error),
    #[error("the editor left without a shutdown request")]
    Disconnected,
}
