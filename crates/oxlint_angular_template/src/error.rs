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
}
