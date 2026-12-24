//! The test cases of angular-eslint, ESLint and typescript-eslint, with what ESLint reports on each.
//! `scripts/generate-rule-cases.mjs` writes them.

#![expect(
    clippy::indexing_slicing,
    clippy::unwrap_used,
    reason = "helpers of tests are not covered by clippy.toml"
)]

use std::{fs, path::Path};

use oxlint_angular_template_linter::{Config, Linter};
use serde_json::{Value, json};

/// A message with the bytes it is at.
type Report = (String, u32, u32);

/// Whether options are for what this linter refuses to pretend it checks.
fn needs_types_or_scopes(options: &Value) -> bool {
    options.as_array().unwrap().iter().any(|option| {
        let modifiers = option["modifiers"].as_array();
        option["useTypeChecking"] == true
            || option.get("types").is_some()
            || modifiers.is_some_and(|modifiers| modifiers.contains(&json!("unused")))
    })
}

/// What is reported on each case of a file that differs from what ESLint does.
fn differences(path: &Path) -> Vec<String> {
    let rule = match path.file_stem().unwrap().to_str().unwrap() {
        "selectors" => "no-restricted-syntax",
        rule => rule,
    };
    let name = match rule {
        "max-len" | "no-restricted-syntax" | "no-undef-init" | "spaced-comment" => {
            format!("eslint/{rule}")
        }
        "naming-convention" => format!("@typescript-eslint/{rule}"),
        _ => format!("@angular-eslint/{rule}"),
    };
    let cases: Vec<Value> = serde_json::from_str(&fs::read_to_string(path).unwrap()).unwrap();
    assert!(!cases.is_empty(), "{rule}");
    let mut differences = Vec::new();
    for case in cases {
        let source = case["code"].as_str().unwrap();
        let mut entry = vec![json!("error")];
        entry.extend(case["options"].as_array().unwrap().iter().cloned());
        let config = json!({ "rules": { name.as_str(): entry } }).to_string();
        if needs_types_or_scopes(&case["options"]) {
            assert!(Config::from_json(&config).is_err(), "{config}");
            continue;
        }
        let expected: Vec<Report> = serde_json::from_value(case["reports"].clone()).unwrap();
        let reported = Config::from_json(&config).map(|config| {
            let diagnostics = Linter::new(config).lint_component(source).into_iter();
            let mut reported = diagnostics
                .filter(|diagnostic| [rule, "syntax"].contains(&diagnostic.rule))
                .map(|it| (it.message, it.span.start, it.span.end))
                .collect::<Vec<Report>>();
            reported.sort_by(|a, b| (a.1, a.2, &a.0).cmp(&(b.1, b.2, &b.0)));
            reported
        });
        if !matches!(&reported, Ok(reported) if *reported == expected) {
            differences.push(format!(
                "{rule} {}\n{source}\n  expected {expected:?}\n  reported {reported:?}",
                case["options"]
            ));
        }
    }
    differences
}

#[test]
fn reports_what_eslint_does() {
    let directory = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/cases");
    let files = fs::read_dir(directory).unwrap().map(|entry| entry.unwrap().path());
    let differences = files.flat_map(|path| differences(&path)).collect::<Vec<_>>();
    assert!(
        differences.is_empty(),
        "{}\n{} differences",
        differences.join("\n\n"),
        differences.len()
    );
}
