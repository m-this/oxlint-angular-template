//! `--fix` and `--fix-suggestions`, on files.

#![expect(clippy::unwrap_used, reason = "helpers of tests are not covered by clippy.toml")]

use std::{fs, path::Path, process::Command};

const SOURCE: &str = "{{ a == 'b' }}\n{{ c == d }}\n";

fn run(directory: &Path, arguments: &[&str]) -> (Option<i32>, String) {
    let output = Command::new(env!("CARGO_BIN_EXE_oxlint-angular-template"))
        .args(["--format", "unix"])
        .args(arguments)
        .current_dir(directory)
        .output()
        .unwrap();
    (output.status.code(), fs::read_to_string(directory.join("a.html")).unwrap())
}

#[test]
fn writes_the_files_only_when_asked_to() {
    let directory = Path::new(env!("CARGO_TARGET_TMPDIR")).join("fixes");
    fs::create_dir_all(&directory).unwrap();
    fs::write(directory.join("a.html"), SOURCE).unwrap();

    assert_eq!(run(&directory, &[]), (Some(1), SOURCE.to_owned()));
    let safe = "{{ a === 'b' }}\n{{ c == d }}\n";
    assert_eq!(run(&directory, &["--fix"]), (Some(1), safe.to_owned()));
    let all = "{{ a === 'b' }}\n{{ c === d }}\n";
    let both = ["--fix", "--fix-suggestions"];
    assert_eq!(run(&directory, &both), (Some(0), all.to_owned()));
    assert_eq!(run(&directory, &both), (Some(0), all.to_owned()));
}
