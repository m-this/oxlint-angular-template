use std::path::{Path, PathBuf};

use ignore::{Walk, WalkBuilder};

use crate::error::CliError;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum FileKind {
    Template,
    Component,
}

#[derive(Debug)]
pub(crate) struct LintedFile {
    pub(crate) path: PathBuf,
    pub(crate) kind: FileKind,
}

/// The files to lint under `paths`, sorted. Skips hidden and git-ignored files and
/// `node_modules`, but takes a file named in `paths` as it is.
pub(crate) fn find(paths: &[PathBuf]) -> Result<Vec<LintedFile>, CliError> {
    let current = [PathBuf::from(".")];
    let paths = if paths.is_empty() { &current } else { paths };
    let mut files = Vec::new();
    for path in paths {
        for entry in walk(path, |_| true) {
            let path = entry?.into_path();
            if let Some(kind) = kind(&path)
                && path.is_file()
            {
                let path = path.strip_prefix(".").map(Path::to_path_buf).unwrap_or(path);
                files.push(LintedFile { path, kind });
            }
        }
    }
    files.sort_unstable_by(|a, b| a.path.cmp(&b.path));
    files.dedup_by(|a, b| a.path == b.path);
    Ok(files)
}

/// Whether [`find`] takes `path` when it lists `directory`, which has it.
pub(crate) fn is_listed(directory: &Path, path: &Path) -> bool {
    let target = path.to_path_buf();
    let mut entries = walk(directory, move |path| target.starts_with(path)).flatten();
    entries.any(|entry| entry.path() == path)
}

fn walk(path: &Path, is_wanted: impl Fn(&Path) -> bool + Send + Sync + 'static) -> Walk {
    WalkBuilder::new(path)
        .filter_entry(move |entry| entry.file_name() != "node_modules" && is_wanted(entry.path()))
        .build()
}

pub(crate) fn kind(path: &Path) -> Option<FileKind> {
    match path.extension()?.to_str()? {
        "ts" => Some(FileKind::Component),
        "html" => Some(FileKind::Template),
        _ => None,
    }
}
