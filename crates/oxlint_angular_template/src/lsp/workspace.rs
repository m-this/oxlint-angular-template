//! Where the documents of an editor are, and where the command line would lint them from.

use std::path::{Path, PathBuf};

use lsp_types::{InitializeParams, Uri, WorkspaceFolder};

use crate::run::CONFIG_FILE;

/// The path of a `file:` URI.
pub(super) fn path(uri: &Uri) -> Option<PathBuf> {
    if !uri.scheme()?.as_str().eq_ignore_ascii_case("file") {
        return None;
    }
    let path = uri.path().as_estr().decode().into_string().ok()?;
    let host = uri.authority().map_or("", |authority| authority.host().as_str());
    if cfg!(windows) {
        return Some(windows_path(host, &path));
    }
    Some(PathBuf::from(&*path))
}

/// `/c:/a` is `c:/a`, and `/share/a` of a host is `//host/share/a`.
fn windows_path(host: &str, path: &str) -> PathBuf {
    if !host.is_empty() && !host.eq_ignore_ascii_case("localhost") {
        return PathBuf::from(format!("//{host}{path}").replace('/', "\\"));
    }
    PathBuf::from(path.strip_prefix('/').unwrap_or(path).replace('/', "\\"))
}

/// The folders open in the editor, by the newest of the ways to tell them the editor uses.
pub(super) fn folders(params: InitializeParams) -> Vec<PathBuf> {
    if let Some(folders) = params.workspace_folders {
        return folders.iter().filter_map(folder_path).collect();
    }
    #[expect(deprecated, reason = "older editors have nothing else")]
    let root = params.root_uri;
    root.as_ref().and_then(path).into_iter().collect()
}

pub(super) fn folder_path(folder: &WorkspaceFolder) -> Option<PathBuf> {
    path(&folder.uri)
}

/// The directory to run the command line in for a file: the closest one with a configuration in
/// the folder open in the editor, else this folder, else the directory of the file.
pub(super) fn directory<'a>(file: &'a Path, folders: &'a [PathBuf], has_config: bool) -> &'a Path {
    let folder = folders
        .iter()
        .filter(|folder| file.starts_with(folder))
        .max_by_key(|folder| folder.components().count());
    let is_inside = |directory: &&Path| folder.is_none_or(|folder| directory.starts_with(folder));
    let mut directories = file.ancestors().skip(1).take_while(is_inside);
    let configured = directories.find(|it| !has_config && it.join(CONFIG_FILE).is_file());
    configured.or(folder.map(PathBuf::as_path)).or(file.parent()).unwrap_or(file)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_file_uris_only() {
        let path = |uri: &str| path(&uri.parse().unwrap());
        assert_eq!(path("untitled:Untitled-1"), None);
        assert_eq!(path("git:/a.html"), None);
        if cfg!(not(windows)) {
            let expected = Some(PathBuf::from("/a b/é.html"));
            assert_eq!(path("file:///a%20b/%C3%A9.html"), expected);
        }
    }

    #[test]
    fn reads_drives_and_shares() {
        assert_eq!(windows_path("", "/c:/a/b.html"), Path::new(r"c:\a\b.html"));
        assert_eq!(windows_path("host", "/share/b.html"), Path::new(r"\\host\share\b.html"));
    }
}
