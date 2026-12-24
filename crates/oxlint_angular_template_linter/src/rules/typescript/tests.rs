use std::path::Path;

use crate::{Config, FixKinds, Linter, rules::tests::refused};

/// Each source with its fixes and its lonely suggestions, which must leave nothing to report.
fn assert_fixes(rule: &str, options: &str, cases: &[(&str, &str)]) {
    let json = format!(r#"{{ "rules": {{ "{rule}": ["error"{options}] }} }}"#);
    let linter = Linter::new(Config::from_json(&json).unwrap());
    for (source, expected) in cases {
        let kinds = FixKinds { fixes: true, suggestions: true };
        let fixed = linter.fix_component_at(Path::new("a.ts"), (*source).to_owned(), kinds);
        assert_eq!(fixed.source, *expected, "{source}");
        assert_eq!(fixed.diagnostics.is_empty(), source != expected, "{source}");
    }
}

#[test]
fn adds_and_removes_spaces_in_comments() {
    assert_fixes(
        "spaced-comment",
        r#", "always", { "markers": ["/"], "block": { "balanced": true } }"#,
        &[("//a\n///b\n/**c*/\n/*é*/", "// a\n/// b\n/** c */\n/* é */"), ("a; //b", "a; // b")],
    );
    assert_fixes(
        "spaced-comment",
        r#", "never", { "block": { "balanced": true } }"#,
        &[("//  a\n/* \tb  */\n/** c */", "//a\n/*b*/\n/**c*/")],
    );
}

#[test]
fn removes_undefined() {
    assert_fixes(
        "no-undef-init",
        "",
        &[
            (
                "let a = undefined, b: string | undefined = undefined;",
                "let a, b: string | undefined;",
            ),
            // It would change what a loop does, or the code around
            ("var a = undefined;", "var a = undefined;"),
            ("let { a } = undefined;", "let { a } = undefined;"),
            ("let a = /* why */ undefined;", "let a = /* why */ undefined;"),
        ],
    );
}

#[test]
fn adds_readonly() {
    assert_fixes(
        "prefer-signals",
        "",
        &[
            (
                "class A { a = signal(1); private static b: Signal<string>; #c = computed(() => 1) }",
                "class A { readonly a = signal(1); private static readonly b: Signal<string>; \
                 readonly #c = computed(() => 1) }",
            ),
            ("class A { ['a'] = signal(1) }", "class A { ['a'] = signal(1) }"),
        ],
    );
    assert_fixes(
        "prefer-output-readonly",
        "",
        &[(
            "class A { @Output() a = b; c = output() }",
            "class A { @Output() readonly a = b; readonly c = output() }",
        )],
    );
}

#[test]
fn refuses_other_options() {
    let selector = &[
        "1",
        "[]",
        "{}",
        r#"{ "type": "element" }"#,
        r#"{ "type": "class", "style": "camelCase" }"#,
        r#"{ "type": "element", "style": "snake_case" }"#,
        r#"{ "type": "element", "style": "camelCase", "prefixes": "app" }"#,
        r#"{ "type": "element", "style": "camelCase", "prefix": "(" }"#,
        r#"[{ "type": "element", "style": "camelCase" }, { "type": "element", "style": "kebab-case" }]"#,
        r#"[{ "type": ["element", "attribute"], "style": "camelCase" }]"#,
    ];
    let naming = &[
        "1",
        "{}",
        r#"{ "selector": "variable" }"#,
        r#"{ "selector": "variables", "format": null }"#,
        r#"{ "selector": "variable", "format": ["kebab-case"] }"#,
        r#"{ "selector": "variable", "format": null, "modifiers": ["static"] }"#,
        r#"{ "selector": "variable", "format": null, "modifiers": ["let"] }"#,
        r#"{ "selector": "variable", "format": null, "modifiers": ["unused"] }"#,
        r#"{ "selector": "variable", "format": null, "types": ["string"] }"#,
        r#"{ "selector": "variable", "format": null, "leadingUnderscore": "never" }"#,
        r#"{ "selector": "variable", "format": null, "prefix": [""] }"#,
        r#"{ "selector": "variable", "format": null, "custom": { "regex": "a" } }"#,
        r#"{ "selector": "variable", "format": null, "filter": "(" }"#,
        r#"{ "selector": "variable", "format": null, "filters": "a" }"#,
    ];
    let spaced = &[
        r#""sometimes""#,
        r#""always", []"#,
        r#""always", { "marker": ["/"] }"#,
        r#""always", { "line": { "balanced": true } }"#,
        r#""always", { "block": true }"#,
    ];
    insta::assert_snapshot!(
        [
            refused("component-selector", selector),
            refused("naming-convention", naming),
            refused("spaced-comment", spaced),
            refused(
                "component-class-suffix",
                &[r#"{ "suffix": ["Page"] }"#, r#"{ "suffixes": "Page" }"#]
            ),
            refused("no-input-rename", &[r#"{ "allowed": ["a"] }"#]),
            refused("no-output-rename", &[r#"{ "allowedNames": ["a"] }"#]),
            refused("no-undef-init", &["{ \"a\": 1 }"]),
            refused("prefer-inject", &["1"]),
            refused(
                "prefer-on-push-component-change-detection",
                &[r#"{ "allowExplicitOnPush": 1 }"#]
            ),
            refused("prefer-standalone", &[r#"{ "allowExplicitOnPush": true }"#]),
            refused(
                "prefer-signals",
                &[r#"{ "useTypeChecking": true }"#, r#"{ "preferInputs": true }"#]
            ),
        ]
        .join("\n")
    );
}
