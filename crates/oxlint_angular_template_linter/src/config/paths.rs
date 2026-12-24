//! Paths and patterns, matched as oxlint matches them.

use std::path::{Component, Path, PathBuf};

use ignore::gitignore::{Gitignore, GitignoreBuilder};

use super::ConfigError;

/// `path` from the root of the file system, without `.` and `..`. Symbolic links stay.
pub(super) fn absolute(path: &Path) -> PathBuf {
    let path = if path.as_os_str().is_empty() { Path::new(".") } else { path };
    // Only fails without a current directory, where the path as written is all there is.
    let path = std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf());
    let mut normal = PathBuf::new();
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                normal.pop();
            }
            component => normal.push(component),
        }
    }
    normal
}

pub(super) fn validate(globs: &[String]) -> Result<(), ConfigError> {
    globs
        .iter()
        .try_for_each(|glob| fast_glob::validate(glob).map_err(|error| invalid(glob, &error)))
}

/// The globs of `files` and `excludeFiles`: one without a `/` matches in every directory.
pub(super) fn globs(patterns: &[String]) -> Result<Vec<String>, ConfigError> {
    validate(patterns)?;
    let globs = patterns.iter().map(|pattern| match pattern.strip_prefix("./") {
        Some(local) => local.to_owned(),
        None if pattern.contains('/') => pattern.clone(),
        None => format!("**/{pattern}"),
    });
    Ok(globs.collect())
}

pub(super) fn ignore_matcher(root: &Path, patterns: &[String]) -> Result<Gitignore, ConfigError> {
    let mut builder = GitignoreBuilder::new(root);
    for pattern in patterns {
        let path = pattern.strip_prefix('!').unwrap_or(pattern);
        if path.split('/').any(|segment| segment.trim_end() == "..") {
            return Err(invalid(pattern, &"`..` is not supported"));
        }
        builder.add_line(None, pattern).map_err(|error| invalid(pattern, &error))?;
    }
    builder.build().map_err(|error| invalid(&patterns.join(", "), &error))
}

fn invalid(pattern: &str, problem: &dyn ToString) -> ConfigError {
    ConfigError::Pattern { pattern: pattern.to_owned(), problem: problem.to_string() }
}
