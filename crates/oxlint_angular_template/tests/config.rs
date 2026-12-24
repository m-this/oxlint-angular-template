//! `extends`, `overrides` and `ignorePatterns`, on files.

#![expect(clippy::unwrap_used, reason = "helpers of tests are not covered by clippy.toml")]

use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
};

const TEMPLATE: &str = "{{ a == b }}";

/// A directory of its own for a test, with these files.
fn project(name: &str, files: &[(&str, &str)]) -> PathBuf {
    let directory = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    if directory.exists() {
        fs::remove_dir_all(&directory).unwrap();
    }
    for (path, content) in files {
        let path = directory.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, content).unwrap();
    }
    directory
}

fn run(directory: &Path, arguments: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_oxlint-angular-template"))
        .args(["--format", "unix"])
        .args(arguments)
        .current_dir(directory)
        .output()
        .unwrap()
}

/// The files with a report, their path written with `/` on every system, and its severity.
fn reported(output: &Output) -> Vec<(String, bool)> {
    let report = String::from_utf8(output.stdout.clone()).unwrap();
    let lines = report.lines().filter(|line| line.contains("eqeqeq"));
    let reports = lines.map(|line| {
        let path = line.split(':').next().unwrap();
        (path.replace(std::path::MAIN_SEPARATOR, "/"), line.contains("[Error/"))
    });
    reports.collect()
}

fn error(path: &str) -> (String, bool) {
    (path.to_owned(), true)
}

fn warning(path: &str) -> (String, bool) {
    (path.to_owned(), false)
}

#[test]
fn takes_extended_files_from_the_first_to_the_last_then_its_own() {
    let directory = project(
        "extends",
        &[
            (
                "lint.json",
                r#"{ "extends": ["./shared/first.json", "./shared/last.json"],
                     "overrides": [{ "files": ["own.html"], "rules": { "eqeqeq": "off" } }] }"#,
            ),
            (
                "shared/first.json",
                r#"{ "rules": { "eqeqeq": "off" },
                     "ignorePatterns": ["not-inherited.html"],
                     "overrides": [{ "files": ["own.html", "first.html"], "rules": { "eqeqeq": "error" } }] }"#,
            ),
            ("shared/last.json", r#"{ "rules": { "eqeqeq": "warn" } }"#),
            ("first.html", TEMPLATE),
            ("not-inherited.html", TEMPLATE),
            ("own.html", TEMPLATE),
        ],
    );
    let output = run(&directory, &["--config", "lint.json"]);
    assert_eq!(reported(&output), [error("first.html"), warning("not-inherited.html")]);
}

#[test]
fn resolves_patterns_from_the_directory_of_the_configuration() {
    let directory = project(
        "patterns",
        &[
            (
                "oxlint-angular-template.json",
                r#"{ "ignorePatterns": ["app/generated"],
                     "overrides": [{ "files": ["app/old/**"], "rules": { "eqeqeq": "warn" } }] }"#,
            ),
            ("app/a.html", TEMPLATE),
            ("app/generated/b.html", TEMPLATE),
            ("app/old/c.component.ts", "@Component({ template: '{{ a == b }}' })\nclass C {}"),
        ],
    );
    let output = run(&directory, &[]);
    assert_eq!(reported(&output), [error("app/a.html"), warning("app/old/c.component.ts")]);

    let inside = directory.join("app");
    let arguments = ["-c", "../oxlint-angular-template.json", "generated/b.html", "old"];
    let output = run(&inside, &arguments);
    assert_eq!(reported(&output), [warning("old/c.component.ts")]);
}

#[test]
fn refuses_cycles_and_deep_chains() {
    let mut files = vec![
        ("cycle.json".to_owned(), r#"{ "extends": ["./back.json"] }"#.to_owned()),
        ("back.json".to_owned(), r#"{ "extends": ["./cycle.json"] }"#.to_owned()),
        ("self.json".to_owned(), r#"{ "extends": ["./self.json"] }"#.to_owned()),
        ("broken.json".to_owned(), r#"{ "extends": ["./missing.json"] }"#.to_owned()),
    ];
    for level in 0..17 {
        let next = format!(r#"{{ "extends": ["./{}.json"] }}"#, level + 1);
        files.push((format!("{level}.json"), next));
    }
    files.push(("17.json".to_owned(), "{}".to_owned()));
    // Two extensions at each level read the same files again and again.
    for level in 0..8 {
        let next = format!("./wide{}.json", level + 1);
        let content = format!(r#"{{ "extends": ["{next}", "{next}"] }}"#);
        files.push((format!("wide{level}.json"), content));
    }
    files.push(("wide8.json".to_owned(), "{}".to_owned()));
    let files = files.iter().map(|(path, content)| (path.as_str(), content.as_str()));
    let directory = project("cycles", &files.collect::<Vec<_>>());

    for (config, problem) in [
        ("cycle.json", "goes back to"),
        ("self.json", "goes back to"),
        ("broken.json", "in ./missing.json"),
        ("0.json", "more than 16 levels"),
        ("wide0.json", "more than 64 files"),
    ] {
        let output = run(&directory, &["--config", config]);
        let errors = String::from_utf8(output.stderr).unwrap();
        assert_eq!(output.status.code(), Some(2), "{config}: {errors}");
        assert!(errors.contains(problem), "{config}: {errors}");
    }
    assert_eq!(run(&directory, &["--config", "1.json"]).status.code(), Some(0));
}
