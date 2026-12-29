#![expect(clippy::unwrap_used, reason = "helpers of tests are not covered by clippy.toml")]

use std::{
    path::Path,
    process::{Command, Output},
};

fn run(directory: &Path, arguments: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_oxlint-angular-template"))
        .args(arguments)
        .current_dir(directory)
        // Both force colors, which a CI runner would otherwise write into the snapshots.
        .env_remove("CI")
        .env_remove("FORCE_COLOR")
        .output()
        .unwrap()
}

fn examples() -> &'static Path {
    Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../examples"))
}

fn stdout(output: &Output) -> String {
    String::from_utf8(output.stdout.clone()).unwrap()
}

/// An empty directory of its own for a test.
fn directory(name: &str) -> std::path::PathBuf {
    let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    if path.exists() {
        std::fs::remove_dir_all(&path).unwrap();
    }
    std::fs::create_dir_all(&path).unwrap();
    path
}

#[test]
fn reports_the_examples() {
    let output = run(examples(), &["--format", "unix"]);
    assert_eq!(output.status.code(), Some(1));
    insta::assert_snapshot!(stdout(&output));
}

#[test]
fn draws_the_source_by_default() {
    let output = run(examples(), &["--threads", "1", "counter.component.ts"]);
    assert_eq!(output.status.code(), Some(1));
    let report = stdout(&output);
    let (report, timing) = report.split_once("Finished in ").unwrap();
    assert!(timing.ends_with("ms on 1 file with 5 rules using 1 thread.\n"), "{timing}");
    insta::assert_snapshot!(report);
}

#[test]
fn prints_json() {
    let output = run(examples(), &["--format", "json", "counter.component.ts"]);
    let report = stdout(&output);
    let (diagnostics, _) = report.split_once("\"start_time\"").unwrap();
    insta::assert_snapshot!(diagnostics);
}

#[test]
fn succeeds_without_errors() {
    let output = run(examples(), &["weather.html"]);
    assert_eq!(output.status.code(), Some(0), "{}", stdout(&output));
}

#[test]
fn fails_with_status_2_when_it_cannot_run() {
    for arguments in [&["missing.html"][..], &["--config", "missing.json"], &["--unknown"]] {
        let output = run(examples(), arguments);
        assert_eq!(output.status.code(), Some(2), "{arguments:?}");
        assert_eq!(stdout(&output), "");
        assert!(output.stderr.starts_with(b"oxlint-angular-template: "), "{arguments:?}");
    }
}

#[test]
fn fails_on_warnings_when_asked() {
    let directory = directory("warnings");
    std::fs::write(directory.join("a.html"), "{{ 1.5.2 }}").unwrap();
    std::fs::write(directory.join("b.html"), "<!-- eslint-disable eqeqeq -->\n{{ a }}").unwrap();
    std::fs::write(
        directory.join("strict.json"),
        r#"{ "options": { "maxWarnings": 1, "reportUnusedDisableDirectives": "warn" } }"#,
    )
    .unwrap();
    let report_unused = "--report-unused-disable-directives";
    for (arguments, status) in [
        (&[][..], 0),
        (&["--deny-warnings"], 1),
        (&["--deny-warnings", "b.html"], 0),
        (&["--max-warnings", "1"], 0),
        (&["--max-warnings=0"], 1),
        (&["--max-warnings", "1", report_unused], 1),
        (&["b.html", report_unused], 0),
        (&["b.html", "--report-unused-disable-directives-severity=error"], 1),
        (&["-c", "strict.json"], 1),
        (&["-c", "strict.json", "--max-warnings", "2"], 0),
        (&["-c", "strict.json", "--report-unused-disable-directives-severity=off"], 0),
    ] {
        let output = run(&directory, arguments);
        assert_eq!(output.status.code(), Some(status), "{arguments:?}: {}", stdout(&output));
    }
}

#[test]
fn skips_dependencies() {
    let directory = directory("skipped");
    let template = "{{ a == b }}";
    std::fs::create_dir_all(directory.join("node_modules/dependency")).unwrap();
    std::fs::write(directory.join("node_modules/dependency/a.html"), template).unwrap();
    std::fs::write(directory.join("c.html"), template).unwrap();
    let report = stdout(&run(&directory, &["-f", "unix"]));
    assert!(report.starts_with("c.html:1:4: "), "{report}");
    assert!(report.ends_with("\n1 problem\n"), "{report}");
}

#[test]
fn checks_declaration_files() {
    let directory = directory("declarations");
    let source = "export const Bad_name: string;\nexport declare class A { b(): void; }\n";
    std::fs::write(directory.join("x.d.ts"), source).unwrap();
    std::fs::write(
        directory.join("rules.json"),
        r#"{ "rules": { "naming-convention": ["error", { "selector": "variable", "format": ["camelCase"] }] } }"#,
    )
    .unwrap();
    for arguments in
        [&["-c", "rules.json", "-f", "unix"][..], &["-c", "rules.json", "-f", "unix", "x.d.ts"]]
    {
        let output = run(&directory, arguments);
        assert_eq!(output.status.code(), Some(1), "{arguments:?}");
        let report = stdout(&output);
        assert!(report.starts_with("x.d.ts:1:14: Variable name `Bad_name` must"), "{report}");
        assert!(report.ends_with("\n1 problem\n"), "{report}");
    }
}

#[test]
fn tells_apart_the_rules_that_share_a_name() {
    let directory = directory("shared-names");
    std::fs::write(directory.join("a.ts"), "await a;\n").unwrap();
    std::fs::write(directory.join("b.html"), "<b></b>\n").unwrap();
    std::fs::write(
        directory.join("rules.json"),
        r#"{
            "rules": {
                "max-len": ["error", 2],
                "eslint/max-len": ["error", 2],
                "no-restricted-syntax": ["error", "Element"],
                "eslint/no-restricted-syntax": ["error", "AwaitExpression"]
            }
        }"#,
    )
    .unwrap();
    let report = stdout(&run(&directory, &["-c", "rules.json", "-f", "unix"]));
    let count = |code: &str| report.matches(&format!("/{code}]")).count();
    for code in [
        "eslint(max-len)",
        "eslint(no-restricted-syntax)",
        "angular-template(max-len)",
        "angular-template(no-restricted-syntax)",
    ] {
        assert_eq!(count(code), 1, "{code}: {report}");
    }
}

#[test]
fn checks_and_fixes_typescript_code() {
    let directory = directory("typescript");
    std::fs::write(directory.join("a.ts"), "//a\nlet a_b = 1;\n").unwrap();
    std::fs::write(directory.join("b.html"), "{{ a_b }}").unwrap();
    std::fs::write(
        directory.join("rules.json"),
        r#"{
            "rules": {
                "spaced-comment": "warn",
                "@typescript-eslint/naming-convention": "error",
                "no-restricted-syntax": ["error", "Program"]
            }
        }"#,
    )
    .unwrap();
    let output = run(&directory, &["-c", "rules.json", "-f", "unix", "--fix"]);
    assert_eq!(output.status.code(), Some(1));
    insta::assert_snapshot!(stdout(&output));
    assert_eq!(std::fs::read_to_string(directory.join("a.ts")).unwrap(), "// a\nlet a_b = 1;\n");
}
