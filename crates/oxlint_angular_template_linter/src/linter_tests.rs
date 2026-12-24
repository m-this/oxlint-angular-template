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

#[test]
fn survives_templates_cut_anywhere() {
    let source = r#"<ng-template #t let-a="b"><p i18n="m|d@@id" i18n-title title="é" *ngIf="a | async as b; else t"
        [class]="{ 'a b': c!, ...d }" [(ngModel)]="e" (click)="f($any(g))" style="top: 0">é &amp; {{ h?.[0] | i: 'j' }}</p>
        </ng-template>@for (k of l | async; track k; let m = $index) { {n, plural, =1 {o} other {p}} } @empty {}
        @let q = r + `s${t}`; @boundary {} @error (when $error | async; let u = $error) { <img [src]="u" /> }"#;
    let names = crate::rules::ALL.iter().map(|rule| format!("\"{}\": \"error\"", rule.name));
    let json = format!("{{ \"rules\": {{ {} }} }}", names.collect::<Vec<_>>().join(", "));
    let linter = Linter::new(Config::from_json(&json).unwrap());
    for (index, _) in source.char_indices() {
        let (start, end) = source.split_at(index);
        for part in [start, end] {
            let mut spans = linter.lint_template(part).into_iter().map(|it| it.span);
            assert!(spans.all(|span| part.get(span.start as usize..span.end as usize).is_some()));
        }
    }
}

#[test]
fn refuses_invalid_options() {
    let cases = [
        r#""i18n": ["error", { "boundTextAllowedPattern": "(" }]"#,
        r#""i18n": ["error", { "checkIds": true }]"#,
        r#""attributes-order": ["error", { "order": ["INPUT_BINDING"] }]"#,
        r#""attributes-order": ["error", { "customGroups": [{ "groupName": "a" }] }]"#,
        r#""conditional-complexity": ["error", { "maxComplexity": 0 }]"#,
    ];
    let errors = cases.map(|rule| {
        let error = Config::from_json(&format!(r#"{{ "rules": {{ {rule} }} }}"#)).unwrap_err();
        format!("{rule}\n=> {error}")
    });
    insta::assert_snapshot!(errors.join("\n"));
}
