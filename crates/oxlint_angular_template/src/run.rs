use std::{
    fs::File,
    io::{self, Read},
    num::NonZeroUsize,
    path::Path,
    sync::atomic::{AtomicUsize, Ordering},
    thread,
    time::{Duration, Instant},
};

use oxlint_angular_template_linter::{Config, Diagnostic, Linter, Severity};
use oxlint_angular_template_syntax::limits::{SOURCE_BYTES_MAX, STACK_BYTES_MIN};

use crate::{
    arguments::Arguments,
    error::CliError,
    files::{self, FileKind, LintedFile},
};

const CONFIG_FILE: &str = "oxlint-angular-template.json";
const THREADS_MAX: usize = 64;

#[derive(Debug)]
pub(crate) struct Outcome {
    /// The files with diagnostics, by path.
    pub(crate) reports: Vec<FileReport>,
    pub(crate) files_count: usize,
    pub(crate) rules_count: usize,
    pub(crate) threads_count: usize,
    pub(crate) duration: Duration,
}

#[derive(Debug)]
pub(crate) struct FileReport {
    pub(crate) name: String,
    pub(crate) source: String,
    pub(crate) diagnostics: Vec<Diagnostic>,
}

impl Outcome {
    pub(crate) fn has_errors(&self) -> bool {
        self.severities().any(|severity| severity == Severity::Error)
    }

    pub(crate) fn severities(&self) -> impl Iterator<Item = Severity> {
        let diagnostics = self.reports.iter().flat_map(|report| &report.diagnostics);
        diagnostics.map(|diagnostic| diagnostic.severity)
    }
}

pub(crate) fn run(arguments: &Arguments) -> Result<Outcome, CliError> {
    let start = Instant::now();
    let linter = Linter::new(config(arguments.config.as_deref())?);
    let files = files::find(&arguments.paths)?;
    let threads_count = arguments
        .threads
        .or_else(|| thread::available_parallelism().ok())
        .map_or(1, NonZeroUsize::get)
        .min(files.len())
        .clamp(1, THREADS_MAX);
    let reports = lint_all(&linter, &files, threads_count)?;
    Ok(Outcome {
        reports,
        files_count: files.len(),
        rules_count: linter.rules_count(),
        threads_count,
        duration: start.elapsed(),
    })
}

fn config(path: Option<&Path>) -> Result<Config, CliError> {
    let default = Path::new(CONFIG_FILE);
    let (path, json) = match path {
        Some(path) => (path, read(path)?),
        None if default.is_file() => (default, read(default)?),
        None => (default, "{}".to_owned()),
    };
    Config::from_json(&json).map_err(|source| CliError::Config { path: path.to_path_buf(), source })
}

/// Lints `files` on threads with the stack the parsers need. Fails on the first file, by path,
/// that cannot be read.
fn lint_all(
    linter: &Linter,
    files: &[LintedFile],
    threads_count: usize,
) -> Result<Vec<FileReport>, CliError> {
    let next = AtomicUsize::new(0);
    let work = || {
        let mut reports = Vec::new();
        while let Some((index, file)) = {
            let index = next.fetch_add(1, Ordering::Relaxed);
            files.get(index).map(|file| (index, file))
        } {
            reports.push((index, lint_file(linter, file)));
        }
        reports
    };
    let mut reports = thread::scope(|scope| {
        let workers = (0..threads_count)
            .map(|_| thread::Builder::new().stack_size(STACK_BYTES_MIN).spawn_scoped(scope, work))
            .collect::<Result<Vec<_>, _>>()?;
        let mut reports = Vec::with_capacity(files.len());
        for worker in workers {
            reports.extend(worker.join().map_err(|_| CliError::Worker)?);
        }
        Ok::<_, CliError>(reports)
    })?;
    reports.sort_unstable_by_key(|(index, _)| *index);
    reports.into_iter().filter_map(|(_, report)| report.transpose()).collect()
}

/// The report of a file, or `None` when nothing is wrong with it.
fn lint_file(linter: &Linter, file: &LintedFile) -> Result<Option<FileReport>, CliError> {
    let source = read(&file.path)?;
    let diagnostics = match file.kind {
        FileKind::Template => {
            let file_name = file.path.file_name().unwrap_or_default().to_string_lossy();
            linter.lint_template_file(&file_name, &source)
        }
        FileKind::Component => linter.lint_component(&source),
    };
    let name = file.path.display().to_string();
    Ok((!diagnostics.is_empty()).then_some(FileReport { name, source, diagnostics }))
}

fn read(path: &Path) -> Result<String, CliError> {
    let mut source = String::new();
    let limit = SOURCE_BYTES_MAX as u64 + 1;
    File::open(path)
        .and_then(|file| file.take(limit).read_to_string(&mut source))
        .map_err(|source: io::Error| CliError::Read { path: path.to_path_buf(), source })?;
    if source.len() > SOURCE_BYTES_MAX {
        let path = path.to_path_buf();
        return Err(CliError::FileTooLarge { path, bytes_max: SOURCE_BYTES_MAX });
    }
    Ok(source)
}
