use std::fmt::Write as _;

use crate::{Config, Diagnostic, Linter, Severity};

fn describe(source: &str, diagnostics: &[Diagnostic]) -> String {
    let mut report = String::new();
    for diagnostic in diagnostics {
        let text = diagnostic.span.slice(source);
        writeln!(report, "{:?} {} at `{text}`", diagnostic.severity, diagnostic.rule).unwrap();
    }
    report
}

fn linter() -> Linter {
    Linter::new(Config::recommended().unwrap())
}

fn lint(source: &str) -> String {
    describe(source, &linter().lint_template(source))
}

#[test]
fn comments_disable_rules() {
    let cases = [
        "<!-- eslint-disable-next-line -->\n{{ a == b }}\n{{ c == d }}",
        "<!-- eslint-disable-next-line @angular-eslint/template/eqeqeq -- why -->\n{{ a == !(b | async) }}",
        "<!-- oxlint-disable-next-line no-negated-async, banana-in-box -->\n{{ a == b }}",
        "{{ a == b }} <!-- eslint-disable-line eqeqeq -->\n{{ c == d }}",
        "{{ a == b }}\n<!-- eslint-disable -->\n{{ c == d }}\n<!-- eslint-enable -->\n{{ e == f }}",
        "<!-- eslint-disable -->\n<!-- eslint-enable eqeqeq -->\n{{ a == !(b | async) }}",
        "<!-- eslint-disable eqeqeq -->\n{{ a == !(b | async) }}",
        "<!-- a comment about eslint-disable -->\n{{ a == b }}",
    ];
    let reports = cases.map(|source| format!("{source}\n=> {}", lint(source)));
    insta::assert_snapshot!(reports.join("\n"));
}

#[test]
fn reports_what_it_cannot_check() {
    assert_eq!(lint("@if (a) {"), "Error syntax at `@`\n");
    assert_eq!(
        lint("{{ a b }}{{ c == d }}"),
        "Warning unchecked at `a b`\nError eqeqeq at `c == d`\n"
    );
}

#[test]
fn lints_inline_templates_at_their_place_in_the_component() {
    let source = r"
        const é = a == b;
        @Component({ template: `<p>{{ a == b }}</p>` }) class A {}
        @Component({ template: `<p>${text}</p>` }) class B {}
        @Component({ template: '@if (' }) class C {}
    ";
    let diagnostics = linter().lint_component(source);
    assert_eq!(
        describe(source, &diagnostics),
        "Error eqeqeq at `a == b`\nWarning unchecked at ``<p>${text}</p>``\nError syntax at `(`\n"
    );
    let first = diagnostics.first().unwrap();
    assert_eq!(first.severity, Severity::Error);
    assert_eq!(Some(first.span.start as usize), source.rfind("a == b"));
}

#[test]
fn ignores_files_without_a_component() {
    assert_eq!(linter().lint_component("const a = b == c; ((("), []);
}

#[test]
fn knows_the_name_of_a_file() {
    let json = r#"{ "rules": { "prefer-self-closing-tags": "error" } }"#;
    let linter = Linter::new(Config::from_json(json).unwrap());
    let source = "<app-root></app-root>";
    assert_eq!(linter.lint_template_file("index.html", source), []);
    assert_eq!(linter.lint_template_file("app.component.html", source).len(), 1);
}

#[test]
fn leaves_the_strings_of_inline_templates_alone() {
    let json = r#"{ "rules": { "prefer-template-literal": "error" } }"#;
    let linter = Linter::new(Config::from_json(json).unwrap());
    let template = r#"<p [title]="a + 'px'"></p>"#;
    assert_eq!(linter.lint_template(template).len(), 1);
    let component = format!("@Component({{ template: `{template}` }}) class A {{}}");
    assert_eq!(linter.lint_component(&component), []);
}
