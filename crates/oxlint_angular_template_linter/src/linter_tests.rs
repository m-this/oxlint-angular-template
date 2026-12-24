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
fn checks_code_only_angular_accepts() {
    let report =
        lint("{{ { `a b`: c == d } }}{{ delete(a == b) }}{{ a ?? b || c == d }}{{ class == 1 }}");
    assert_eq!(
        report,
        "Error eqeqeq at `c == d`\nError eqeqeq at `a == b`\nError eqeqeq at `c == d`\n\
         Error eqeqeq at `class == 1`\n"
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
        "Error eqeqeq at `a == b`\nWarning unchecked at `${text}`\nError syntax at `(`\n"
    );
    let first = diagnostics.first().unwrap();
    assert_eq!(first.severity, Severity::Error);
    assert_eq!(Some(first.span.start as usize), source.rfind("a == b"));
}

fn lint_inline(config: &str, before: &str, template: &str) -> String {
    let source = format!("{before}\n@Component({{ template: {template} }}) class A {{}}");
    let linter = Linter::new(Config::from_json(config).unwrap());
    describe(&source, &linter.lint_component(&source))
}

#[test]
fn typescript_comments_disable_rules_in_inline_templates() {
    let component = |before: &str, template: &str| {
        format!("@Component({{\n  {before}template: {template},\n}}) class A {{}}\n")
    };
    let lines = "`\n  {{ a == b }}\n  {{ !(c | async) }}\n`";
    let cases = [
        component("// eslint-disable-next-line @angular-eslint/template/eqeqeq -- why\n  ", lines),
        component("/* oxlint-disable-next-line */\n  ", lines),
        component("// eslint-disable-next-line eqeqeq\n  ", lines),
        component(
            "// eslint-disable-next-line angular-template/eqeqeq, no-negated-async\n  ",
            lines,
        ),
        component("// eslint-disable-next-line\n  selector: 'a',\n  ", lines),
        component("/* eslint-disable-line */ ", "'{{ a == b }}'"),
        component("/* eslint-disable-line */ ", lines),
        format!("/* eslint-disable @angular-eslint/template/eqeqeq */\n{}", component("", lines)),
        format!(
            "/* eslint-disable */\n{}/* eslint-enable */\n{}",
            component("", lines),
            component("", "'{{ d == e }}'")
        ),
        format!(
            "{}{}",
            component("", "'<!-- eslint-disable -->{{ a == b }}'"),
            component("", "'{{ d == e }}'")
        ),
        format!("// eslint-disable-next-line\nconst text = {lines};\n{}", component("", "text")),
        component("// eslint-disable-next-line\n  ", "`{{ a == b }}\n${unknown}`"),
    ];
    let reports = cases.map(|source| {
        let report = describe(&source, &linter().lint_component(&source));
        format!("{source}=> {report}")
    });
    insta::assert_snapshot!(reports.join("\n"));
}

#[test]
fn lints_inline_templates_with_escape_sequences_and_constants() {
    let cases = [
        ("", r#"'<p title="{{ a == \'b\' }}">\n{{ é == c }}</p>'"#),
        (
            "const kind = 'link', size = 2;",
            "`<button type=\"${kind}\">{{ a == ${size} }}</button>`",
        ),
        ("const kind = 'button';", "`<button type=\"${kind}\"></button>`"),
        ("const text = `{{ a == b }}`;", "text"),
        ("", "'<p>' +\n '{{ a == b }}' + '</p>'"),
        ("", r"'<!-- eslint-disable-next-line eqeqeq -->\n{{ a == b }}\n{{ c == d }}'"),
        ("const open = '@if (';", "`<p></p>${open}`"),
        ("", "read('a.html')"),
    ];
    let config = r#"{ "rules": { "button-has-type": "error" } }"#;
    let reports = cases.map(|(before, template)| {
        format!("{before}\n{template}\n=> {}", lint_inline(config, before, template))
    });
    insta::assert_snapshot!(reports.join("\n"));
}

/// Every rule, on templates that only the value of `x` makes right or wrong.
#[test]
fn reports_nothing_that_depends_on_an_unknown_value() {
    let names = crate::rules::ALL.iter().map(|rule| format!(r#""{}": "error""#, rule.name));
    let config = format!(r#"{{ "rules": {{ {} }} }}"#, names.collect::<Vec<_>>().join(", "));
    for template in [
        "<button ${x}></button>",
        "<button type=\"${x}\"></button>",
        "<button type=\"${x}ton\"></button>",
        "<button [type]=\"'${x}'\"></button>",
        "<${x}>a</${x}>",
        "${x}</p>",
        "<p>${x}",
        "@if (a) { ${x}",
        "@${x} (a) {}",
        "@if (a) {} ${x} @if (!a) {}",
        "@if (${x}) {} @if (!${x}) {}",
        "@switch (a) { @case (1) {} ${x} }",
        "@for (a of b; track ${x}) {}",
        "@for (a of b; ${x}) {}",
        "@for (a of b; track a; let i = ${x}) { {{ i }} }",
        "{{ a ${x} b }}",
        "{{ a ${x}= b }}",
        "{{ a == ${x} }}",
        "{{ !(a | ${x}) }}",
        "{{ ${x} }}",
        "<p ${x}=\"a b\" [${x}]=\"'a'\" (${x})=\"b\"></p>",
        "<p *${x}=\"a\"></p>",
        "@let a = ${x};",
        "&${x};",
        "<!-- ${x} -->",
        "<style>${x}</style>",
    ] {
        let report =
            lint_inline(&config, "import { x } from './x';", &format!("`${{y}}<i></i>{template}`"));
        assert_eq!(report, "Warning unchecked at `${y}`\n", "{template}");
    }
}

#[test]
fn reports_what_an_unknown_value_does_not_change() {
    let template = "`<p>${x} {{ a == b }}</p>{{ c d }}<i ([e])=\"f\">${x}</i>`";
    assert_eq!(
        lint_inline("{}", "", template),
        "Warning unchecked at `${x}`\nError eqeqeq at `a == b`\nWarning unchecked at `c d`\n\
         Error banana-in-box at `([e])=\"f\"`\n"
    );
}

#[test]
fn accessibility_rules_run_next_to_an_unknown_value_when_a_tag_is_enough() {
    let config = r#"{ "rules": {
        "alt-text": "error",
        "no-autofocus": "error",
        "no-distracting-elements": "error",
        "role-has-required-aria": "error",
        "table-scope": "error",
        "valid-aria": "error"
    } }"#;
    let template = "`<blink></blink><div role=\"slider\"></div><td scope=\"row\"></td>\
                    <p aria-labell=\"a\"></p>`";
    let reports = "Error no-distracting-elements at `<blink>`\n\
                   Error role-has-required-aria at `role=\"slider\"`\n\
                   Error table-scope at `scope=\"row\"`\n\
                   Error valid-aria at `aria-labell=\"a\"`\n";
    assert_eq!(lint_inline(config, "", template), reports);
    // An `<object>` may get its text from the value, and `autofocus` its `<dialog>`
    let with_value = template.replacen('`', "`<object>${x}</object><input autofocus>", 1);
    let expected = format!("Warning unchecked at `${{x}}`\n{reports}");
    assert_eq!(lint_inline(config, "", &with_value), expected);
}

#[test]
fn ignores_files_without_a_component() {
    assert_eq!(linter().lint_component("const a = b == c; ((("), []);
}
