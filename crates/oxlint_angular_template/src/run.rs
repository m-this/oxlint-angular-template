use std::{
    fs::{self, File},
    io::{self, Read},
    num::NonZeroUsize,
    path::Path,
    sync::atomic::{AtomicUsize, Ordering},
    thread,
    time::{Duration, Instant},
};

use oxlint_angular_template_linter::{Config, Diagnostic, FixKinds, Fixed, Linter, Severity};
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
    let mut files = files::find(&arguments.paths)?;
    files.retain(|file| !linter.is_ignored(&file.path));
    let threads_count = arguments
        .threads
        .or_else(|| thread::available_parallelism().ok())
        .map_or(1, NonZeroUsize::get)
        .min(files.len())
        .clamp(1, THREADS_MAX);
    let reports = lint_all(&linter, &files, arguments.fix, threads_count)?;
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
    let (path, config) = match path {
        Some(path) => (path, Config::from_file(path)),
        None if default.is_file() => (default, Config::from_file(default)),
        None => (default, Config::recommended()),
    };
    config.map_err(|source| CliError::Config { path: path.to_path_buf(), source })
}

/// Lints `files` on threads with the stack the parsers need. Fails on the first file, by path,
/// that cannot be read.
fn lint_all(
    linter: &Linter,
    files: &[LintedFile],
    fix: FixKinds,
    threads_count: usize,
) -> Result<Vec<FileReport>, CliError> {
    let next = AtomicUsize::new(0);
    let work = || {
        let mut reports = Vec::new();
        while let Some((index, file)) = {
            let index = next.fetch_add(1, Ordering::Relaxed);
            files.get(index).map(|file| (index, file))
        } {
            reports.push((index, lint_file(linter, file, fix)));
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

/// The report of a file, or `None` when nothing is wrong with it. Writes the file back when fixes
/// changed it.
fn lint_file(
    linter: &Linter,
    file: &LintedFile,
    fix: FixKinds,
) -> Result<Option<FileReport>, CliError> {
    let path = &file.path;
    let mut source = read(path)?;
    let diagnostics = if fix == FixKinds::default() {
        match file.kind {
            FileKind::Template => linter.lint_template_at(path, &source),
            FileKind::Component => linter.lint_component_at(path, &source),
        }
    } else {
        let Fixed { source: fixed, diagnostics } = match file.kind {
            FileKind::Template => linter.fix_template_at(path, source.clone(), fix),
            FileKind::Component => linter.fix_component_at(path, source.clone(), fix),
        };
        if fixed != source {
            fs::write(path, &fixed)
                .map_err(|source| CliError::Write { path: path.clone(), source })?;
            source = fixed;
        }
        diagnostics
    };
    let name = path.display().to_string();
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
