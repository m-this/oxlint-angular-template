use std::path::{Path, PathBuf};

use ignore::WalkBuilder;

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
        let walk = WalkBuilder::new(path)
            .filter_entry(|entry| entry.file_name() != "node_modules")
            .build();
        for entry in walk {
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

fn kind(path: &Path) -> Option<FileKind> {
    let stem = Path::new(path.file_stem()?);
    match (path.extension()?.to_str()?, stem.extension()) {
        ("ts", Some(inner)) if inner == "d" => None,
        ("ts", _) => Some(FileKind::Component),
        ("html", _) => Some(FileKind::Template),
        _ => None,
    }
}
