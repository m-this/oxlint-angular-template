//! The fixed sources are those of angular-eslint's tests.

use std::path::Path;

use crate::{Config, FixKinds, Linter};

const FIXES: FixKinds = FixKinds { fixes: true, suggestions: false };
const SUGGESTIONS: FixKinds = FixKinds { fixes: false, suggestions: true };

fn linter(rule: &str, options: &str) -> Linter {
    let rules = super::ALL.iter().map(|definition| {
        let level = if definition.name == rule { "error" } else { "off" };
        let options = if definition.name == rule { options } else { "" };
        format!(r#""{}": ["{level}"{options}]"#, definition.name)
    });
    let json = format!(r#"{{ "rules": {{ {} }} }}"#, rules.collect::<Vec<_>>().join(", "));
    Linter::new(Config::from_json(&json).unwrap())
}

/// Checks each fixed source, and that fixing it again changes nothing.
fn assert_fixes(rule: &str, kinds: FixKinds, cases: &[(&str, &str)]) {
    let linter = linter(rule, "");
    for (source, expected) in cases {
        let fixed = linter.fix_template_at(Path::new("a.html"), (*source).to_owned(), kinds);
        assert_eq!(fixed.source, *expected, "{source}");
        let again = linter.fix_template_at(Path::new("a.html"), fixed.source, kinds);
        assert_eq!(again.source, *expected, "a second run on {source}");
    }
}

fn assert_unchanged(rule: &str, kinds: FixKinds, sources: &[&str]) {
    let cases = sources.iter().map(|source| (*source, *source)).collect::<Vec<_>>();
    assert_fixes(rule, kinds, &cases);
}

#[test]
fn banana_in_box() {
    assert_fixes(
        "banana-in-box",
        FIXES,
        &[
            (r#"<input ([ngModel])="name">"#, r#"<input [(ngModel)]="name">"#),
            (r#"<a ([a])="x" ([b])="y"></a>"#, r#"<a [(a)]="x" [(b)]="y"></a>"#),
        ],
    );
    // The brackets are not all there is, so a fix would drop the rest
    assert_unchanged("banana-in-box", FIXES, &[r#"<a (b[c])="x"></a>"#, r#"<a on-[c]="x"></a>"#]);
}

#[test]
fn eqeqeq() {
    let safe = [
        ("{{ a == 'b' }}", "{{ a === 'b' }}"),
        ("{{ 'b' != a }}", "{{ 'b' !== a }}"),
        (r#"<p [x]="a=='b'"></p>"#, r#"<p [x]="a==='b'"></p>"#),
    ];
    assert_fixes("eqeqeq", FIXES, &safe);
    assert_unchanged("eqeqeq", SUGGESTIONS, &["{{ a == 'b' }}"]);
    assert_unchanged("eqeqeq", FIXES, &["{{ a == b }}", "{{ a == '1' }}", "{{ a != null }}"]);
    assert_fixes(
        "eqeqeq",
        SUGGESTIONS,
        &[
            ("{{ a == b }}", "{{ a === b }}"),
            ("{{ a != '1' }}", "{{ a !== '1' }}"),
            ("{{ (a == b) != c }}", "{{ (a === b) !== c }}"),
        ],
    );
}

#[test]
fn no_negated_async() {
    assert_fixes("no-negated-async", SUGGESTIONS, &[("{{ !a | async }}", "{{ a | async }}")]);
    // Three suggestions: none is taken for the author
    let source = r#"<p *ngIf="!(a | async)"></p>"#;
    assert_unchanged("no-negated-async", SUGGESTIONS, &[source]);
    assert_unchanged("no-negated-async", FIXES, &[source, "{{ !a | async }}"]);

    let found = linter("no-negated-async", "").lint_template(source);
    let remedy = format!("{:?}", found.first().unwrap().remedy);
    for suggestion in ["Compare with `false`", "Compare with `null`", "Compare with `undefined`"] {
        assert!(remedy.contains(suggestion), "{remedy}");
    }
}

#[test]
fn no_interpolation_in_attributes() {
    assert_fixes(
        "no-interpolation-in-attributes",
        FIXES,
        &[
            (r#"<a title="{{ name }}"></a>"#, r#"<a [title]="name"></a>"#),
            (r#"<a title='{{ "a" }}'></a>"#, r#"<a [title]='"a"'></a>"#),
            ("<a title={{name}}></a>", r#"<a [title]="name"></a>"#),
        ],
    );
    assert_unchanged(
        "no-interpolation-in-attributes",
        FIXES,
        &[
            r#"<a title="a {{ b }}"></a>"#,
            r#"<a title="{{ a }}{{ b }}"></a>"#,
            r#"<a title="{{ a && b }}"></a>"#,
            r#"<a i18n-title title="{{ a }}"></a>"#,
        ],
    );
}

#[test]
fn prefer_static_string_properties() {
    assert_fixes(
        "prefer-static-string-properties",
        FIXES,
        &[
            (r#"<a [title]="'b'"></a>"#, r#"<a title="b"></a>"#),
            (r#"<a [title]='"b"'></a>"#, "<a title='b'></a>"),
            (r#"<a bind-title="'a & \'b\' \"'"></a>"#, r#"<a bind-title="'a & \'b\' \"'"></a>"#),
        ],
    );
    assert_unchanged("prefer-static-string-properties", FIXES, &[r#"<a [title]="'{{ b }}'"></a>"#]);
}

#[test]
fn prefer_at_else() {
    assert_fixes(
        "prefer-at-else",
        FIXES,
        &[
            ("@if (a) {x} @if (!a) {y}", "@if (a) {x} @else {y}"),
            ("@if (a) {x} @else {y} @if (!a) {z}", "@if (a) {x} @else {yz} "),
            ("@if (a) {x} @if (!a) {y} @else {z}", "@if (a) {xz} @else {y}"),
            // The third waits for the second to be an `@else`, then has no pair
            ("@if (a) {x} @if (!a) {y} @if (a) {z}", "@if (a) {x} @else {y} @if (a) {z}"),
        ],
    );
    assert_unchanged(
        "prefer-at-else",
        FIXES,
        &["@if (a) {x} @if (!a; as b) {y}", "@if (a) {<p></p>} @else {y} @if (!a) {<p></p>}"],
    );
}

#[test]
fn prefer_contextual_for_variables() {
    let for_each = |lets: &str, body: &str| format!("@for (a of b; track a{lets}) {{ {body} }}");
    let cases = [
        (for_each("; let i = $index", "{{ i }}"), for_each("", "{{ $index }}")),
        (
            for_each("; let i = $index, n = $count", "{{ i + n }}"),
            for_each("", "{{ $index + $count }}"),
        ),
        (for_each("; let i = $index", "{{ f({ i }) }}"), for_each("", "{{ f({ i: $index }) }}")),
        (
            for_each("", "{{ $index === 0 }} {{ b.length }}"),
            for_each("", "{{ $first }} {{ $count }}"),
        ),
    ];
    let cases = cases.iter().map(|(source, fixed)| (source.as_str(), fixed.as_str()));
    assert_fixes("prefer-contextual-for-variables", FIXES, &cases.collect::<Vec<_>>());
    // The variables do not exist outside of the braces, and `track` only has `$index`
    assert_unchanged(
        "prefer-contextual-for-variables",
        FIXES,
        &[
            "@for (a of b; track a) {} @empty { {{ b.length }} }",
            "@for (a of b; track b.length) {}",
            "@for (a of b; track n; let n = $count) { {{ n }} }",
            "@for (a of b; track a; let i = $index) { @let i = 1; {{ i }} }",
        ],
    );
}

#[test]
fn leaves_disabled_reports_alone() {
    assert_unchanged("eqeqeq", FIXES, &["<!-- eslint-disable eqeqeq -->\n{{ a == 'b' }}"]);
}

#[test]
fn fixes_around_what_comments_disable() {
    assert_fixes(
        "eqeqeq",
        FIXES,
        &[
            (
                "<!-- eslint-disable-next-line eqeqeq -->\n{{ a == 'b' }}\n{{ c == 'd' }}",
                "<!-- eslint-disable-next-line eqeqeq -->\n{{ a == 'b' }}\n{{ c === 'd' }}",
            ),
            (
                "<!-- eslint-disable no-negated-async -->\n{{ a == 'b' }}",
                "<!-- eslint-disable no-negated-async -->\n{{ a === 'b' }}",
            ),
        ],
    );

    let linter = linter("eqeqeq", "");
    let fix =
        |source: &str| linter.fix_component_at(Path::new("a.ts"), source.to_owned(), FIXES).source;
    let components = |comment: &str, fixed: &str| {
        format!(
            "@Component({{\n  {comment}\n  template: `\n{{{{ a == 'b' }}}}\n`,\n}}) class A {{}}\n\
             @Component({{ template: `{{{{ c {fixed} 'd' }}}}` }}) class B {{}}"
        )
    };
    for comment in [
        "// eslint-disable-next-line @angular-eslint/template/eqeqeq",
        "// oxlint-disable-next-line",
    ] {
        assert_eq!(fix(&components(comment, "==")), components(comment, "==="), "{comment}");
    }
    let disabled = "/* eslint-disable angular-template/eqeqeq */\n";
    let source = format!("{disabled}{}", components("", "=="));
    assert_eq!(fix(&source), source);
    // Without its prefix, the rule is the one for TypeScript
    let comment = "// eslint-disable-next-line eqeqeq";
    let expected = components(comment, "===").replace("a ==", "a ===");
    assert_eq!(fix(&components(comment, "==")), expected);
}

#[test]
fn fixes_what_an_inline_template_has_as_it_is() {
    let linter = linter("eqeqeq", "");
    let fix =
        |source: &str| linter.fix_component_at(Path::new("a.ts"), source.to_owned(), FIXES).source;
    let used =
        "@Component({ template: text }) class A {}\n@Component({ template: text }) class B {}";
    for (source, expected) in [
        (
            r#"@Component({ template: 'it\'s\n{{ a == "b" }}' + `{{ c == 'd' }}` }) class A {}"#,
            r#"@Component({ template: 'it\'s\n{{ a === "b" }}' + `{{ c === 'd' }}` }) class A {}"#,
        ),
        (
            &format!("const text = `{{{{ a == 'b' }}}}`;\n{used}"),
            &format!("const text = `{{{{ a === 'b' }}}}`;\n{used}"),
        ),
    ] {
        assert_eq!(fix(source), expected);
        assert_eq!(fix(expected), expected);
    }
    for source in [
        // The comparison is in a constant, which may have other uses
        "const text = `{{ a == 'b' }}`;\n@Component({ template: `<p>${text}</p>` }) class A {}",
        // Nothing tells whether the template can still be read
        "@Component({ template: `${unknown}{{ a == 'b' }}` }) class A {}",
    ] {
        assert_eq!(fix(source), source);
    }
}

#[test]
fn fixes_inline_templates_without_breaking_their_literal() {
    let linter = linter("no-interpolation-in-attributes", "");
    let fix =
        |source: &str| linter.fix_component_at(Path::new("a.ts"), source.to_owned(), FIXES).source;
    let component =
        |template: &str| format!("@Component({{ template: {template} }})\nclass C {{}}");
    assert_eq!(
        fix(&component(r#"'<a title="{{ a }}"></a>'"#)),
        component(r#"'<a [title]="a"></a>'"#)
    );
    // The new quotes would end the string
    let source = component(r#""<a title='{{ a }}'></a>""#);
    assert_eq!(fix(&source), source);
}
