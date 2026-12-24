use std::{fmt::Write as _, path::Path};

use crate::{
    Config, Diagnostic, Linter, Severity,
    rules::{Plugin, RuleDefinition},
};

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
fn comments_in_start_tags_disable_rules() {
    let two = "Error eqeqeq at `b == c`\nError eqeqeq at `e == f`\n";
    let first = "Error eqeqeq at `b == c`\n";
    let last = "Error eqeqeq at `e == f`\n";
    let cases = [
        // The next attribute
        ("<p\n// eslint-disable-next-line eqeqeq\n[a]='b == c'\n[d]='e == f'></p>", last),
        ("<p\n/* oxlint-disable-next-line */\n[a]='b == c'\n[d]='e == f'></p>", last),
        (
            "<p\n/* eslint-disable-next-line eqeqeq --\nwhy */\n[a]='b == c'\n[d]='e == f'></p>",
            last,
        ),
        ("<p\n// eslint-disable-next-line alt-text\n[a]='b == c'\n[d]='e == f'></p>", two),
        // Its line
        ("<p\n[a]='b == c' // eslint-disable-line eqeqeq -- why\n[d]='e == f'></p>", last),
        ("<p\n[a]='b == c'/* eslint-disable-line */\n[d]='e == f'></p>", last),
        ("<p [a]='b == c'\n// eslint-disable-line >\n>{{ e == f }}</p>", two),
        // What follows it, until a comment of any kind enables the rule
        ("<p [a]='b == c' /* eslint-disable eqeqeq */ [d]='e == f'>{{ g == h }}</p>", first),
        ("<p\n// eslint-disable\n[a]='b == c'\n// eslint-enable eqeqeq\n[d]='e == f'></p>", last),
        ("<p /* eslint-disable */ [a]='b == c'><!-- eslint-enable -->{{ e == f }}</p>", last),
        ("<!-- eslint-disable --><br [a]='b == c' /* eslint-enable */ [d]='e == f' />", last),
    ];
    for (source, expected) in cases {
        assert_eq!(lint(source), expected, "{source}");
    }
}

#[test]
fn a_report_on_a_tag_is_where_the_tag_starts() {
    let json = r#"{ "rules": { "button-has-type": "error" } }"#;
    let linter = Linter::new(Config::from_json(json).unwrap());
    let is_reported = |source: &str| !linter.lint_template(source).is_empty();
    assert!(!is_reported("<button // eslint-disable-line button-has-type\n[a]='b'></button>"));
    assert!(!is_reported("<!-- eslint-disable-next-line -->\n<button\n[a]='b'></button>"));
    assert!(is_reported("<button\n// eslint-disable-next-line button-has-type\n[a]='b'></button>"));
    assert!(is_reported("<button\n/* eslint-disable button-has-type */></button>"));
}

#[test]
fn only_comments_in_start_tags_hold_directives() {
    for source in [
        "<a title='// eslint-disable-line' [b]='a == b'></a>",
        "<a title='/* eslint-disable */' [b]='a == b'></a>",
        "<a href='https://a.b//eslint-disable-line' [b]='a == b'></a>",
        "<a href='https://a.b/\n// eslint-disable-next-line\n' [b]='a == b'></a>",
        "<a [/*eslint-disable*/]='c' [b]='a == b'></a>",
        "<p // about eslint-disable\n[b]='a == b'></p>",
        "<p>// eslint-disable-line {{ a == b }}</p>",
        "<p>/* eslint-disable */ {{ a == b }}</p>",
    ] {
        assert_eq!(lint(source), "Error eqeqeq at `a == b`\n", "{source}");
    }
}

#[test]
fn a_comment_does_not_hide_that_a_tag_is_not_closed() {
    for source in [
        "<p // eslint-disable-line>{{ a == b }}</p>",
        "<p /* eslint-disable [b]='a == b'></p>",
        "<p /* eslint-disable */ [b]='a == b'",
    ] {
        let diagnostics = linter().lint_template(source);
        let rules = diagnostics.iter().map(|it| it.rule).collect::<Vec<_>>();
        assert_eq!(rules, ["syntax"], "{source}");
    }
}

#[test]
fn comments_in_start_tags_disable_rules_in_inline_templates() {
    let source = "@Component({ template: `<p\n// eslint-disable-next-line eqeqeq\n[a]='b == c'\n[d]='e == f'></p>` }) class A {}";
    let report = describe(source, &linter().lint_component(source));
    assert_eq!(report, "Error eqeqeq at `e == f`\n");
}

/// The diagnostics of unused directives, with everything else off or on.
fn unused(source: &str, lint: fn(&Linter, &str) -> Vec<Diagnostic>) -> String {
    let config = r#"{ "options": { "reportUnusedDisableDirectives": "warn" } }"#;
    let linter = Linter::new(Config::from_json(config).unwrap());
    let mut report = String::new();
    for diagnostic in lint(&linter, source) {
        let span = diagnostic.span.slice(source);
        writeln!(report, "{} {} at `{span}`", diagnostic.rule, diagnostic.message).unwrap();
    }
    report
}

#[test]
fn reports_unused_directives() {
    let cases = [
        "<!-- eslint-disable-next-line -->\n{{ a }}",
        "<!-- eslint-disable-next-line eqeqeq -- why -->\n{{ a }}",
        "<!-- eslint-disable-next-line eqeqeq -->\n{{ a == b }}",
        "<!-- eslint-disable-next-line @angular-eslint/template/eqeqeq, alt-text, a/b -->\n{{ a == b }}",
        "<!-- eslint-disable-next-line eqeqeq, alt-text, a/b -->\n{{ a }}",
        "{{ a === b }} <!-- oxlint-disable-line eqeqeq -->",
        "{{ a == b }} <!-- eslint-disable-line eqeqeq -->",
        "<!-- eslint-disable -->\n{{ a == b }}\n<!-- eslint-enable -->",
        "<!-- eslint-disable eqeqeq -->\n{{ a }}\n<!-- eslint-enable eqeqeq -->\n{{ a == b }}",
        "<!-- eslint-enable -->\n<!-- eslint-enable eqeqeq, alt-text -->",
        "<!-- eslint-disable -->\n<!-- eslint-disable eqeqeq -->\n{{ a == b }}",
        "<!-- eslint-disable eqeqeq -->\n<!-- eslint-disable-next-line eqeqeq -->\n{{ a == b }}",
        // Nothing tells what is wrong in what is not read
        "<!-- eslint-disable eqeqeq -->\n{{ 1.5.2 }}",
    ];
    let reports =
        cases.map(|source| format!("{source}\n=> {}", unused(source, Linter::lint_template)));
    insta::assert_snapshot!(reports.join("\n"));
}

#[test]
fn reports_unused_directives_in_start_tags() {
    let cases = [
        "<p\n// eslint-disable-next-line eqeqeq -- why\n[a]='b'></p>",
        "<p /* eslint-disable-line */ [a]='b'></p>",
        "<p\n// eslint-disable-next-line eqeqeq\n[a]='b == c'></p>",
        "<p\n/* eslint-disable-next-line eqeqeq, alt-text */\n[a]='b == c'></p>",
        "<p\n[a]='b == c'\n// eslint-disable-next-line eqeqeq\n></p>",
        "<p /* eslint-enable eqeqeq */></p>",
        "<p title='// eslint-disable-line'></p>",
    ];
    let reports =
        cases.map(|source| format!("{source}\n=> {}", unused(source, Linter::lint_template)));
    insta::assert_snapshot!(reports.join("\n"));
}

#[test]
fn reports_unused_directives_in_components() {
    let cases = [
        "// eslint-disable-next-line angular-template/eqeqeq\n@Component({ template: '{{ a }}' }) class A {}",
        "// eslint-disable-next-line angular-template/eqeqeq\n@Component({ template: '{{ a == b }}' }) class A {}",
        // They may be for the rules of TypeScript code
        "// eslint-disable-next-line\n// eslint-disable-next-line eqeqeq\n@Component({ template: '{{ a }}' }) class A {}",
        "/* eslint-disable eqeqeq, angular-template/alt-text */\n@Component({ template: '{{ a }}' }) class A {}",
        "@Component({ template: '<!-- eslint-disable eqeqeq -->{{ a }}' }) class A {}",
        "// eslint-disable-next-line angular-template/eqeqeq\n@Component({ template: `<!-- eslint-disable eqeqeq -->${a}` }) class A {}",
    ];
    let reports =
        cases.map(|source| format!("{source}\n=> {}", unused(source, Linter::lint_component)));
    insta::assert_snapshot!(reports.join("\n"));
}

#[test]
fn reports_unused_directives_of_rules_no_tool_runs() {
    let unused = |external: &str, source: &str| {
        let options =
            format!(r#""reportUnusedDisableDirectives": "warn", "externalRules": {external}"#);
        let config = format!(r#"{{ "options": {{ {options} }} }}"#);
        let linter = Linter::new(Config::from_json(&config).unwrap());
        let is_unused = |it: Diagnostic| {
            assert_eq!(it.rule, "unused-disable-directive");
            it.span.slice(source).to_owned()
        };
        linter.lint_component(source).into_iter().map(is_unused).collect::<Vec<_>>()
    };
    let no_console = "// eslint-disable-next-line no-console";
    let source = format!("{no_console}\nexport const ok = 1;");
    assert_eq!(unused("[]", &source), [no_console]);
    assert_eq!(unused(r#"["no-alert"]"#, &source), [no_console]);
    assert_eq!(unused(r#"["no-console"]"#, &source), [""; 0]);
    assert_eq!(unused(r#"["no-*"]"#, &source), [""; 0]);

    // Another tool may have a use for it, as long as there is one
    let bare = "/* eslint-disable-next-line */";
    let source = format!("{bare}\nexport const ok = 1;");
    assert_eq!(unused("[]", &source), [bare]);
    assert_eq!(unused(r#"["no-console"]"#, &source), [""; 0]);

    let source =
        "/* eslint-disable a/b, c/d */\n/* eslint-enable a/b */\n/* eslint-enable no-alert */";
    assert_eq!(unused(r#"["a/*"]"#, source), ["c/d", "/* eslint-enable no-alert */"]);

    let used = "// eslint-disable-next-line\n@Component({ template: '{{ a == b }}' }) class A {}";
    assert_eq!(unused("[]", used), [""; 0]);

    let template = "<!-- eslint-disable-next-line a/b, eqeqeq -->\n{{ a }}";
    let source = format!("@Component({{ template: `{template}` }}) class A {{}}");
    assert_eq!(unused(r#"["a/*"]"#, &source), ["eqeqeq"]);
}

#[test]
fn comments_turn_rules_off_in_the_whole_file() {
    for (comment, is_off) in [
        ("/* eslint angular-template/eqeqeq: \"off\" */", true),
        ("/*eslint no-console:0, '@angular-eslint/template/eqeqeq': off -- why*/", true),
        ("/* eslint @angular-eslint/template/eqeqeq: [\"off\", { \"a\": 1 }] */", true),
        ("/* eslint eqeqeq: off */", false),
        ("/* eslint angular-template/eqeqeq: \"error\" */", false),
        ("/* eslint angular-template/eqeqeq */", false),
        ("// eslint angular-template/eqeqeq: off", false),
    ] {
        let source =
            format!("@Component({{ template: '{{{{ a == b }}}}' }}) class A {{}}\n{comment}");
        assert_eq!(linter().lint_component(&source).is_empty(), is_off, "{comment}");
    }
    assert_eq!(lint("{{ a == b }}<!-- eslint eqeqeq: off -->"), "");
    assert_eq!(lint("{{ a == b }}<p /* eslint eqeqeq: off */></p>"), "");
    assert_eq!(lint("{{ a == b }}<p\n// eslint eqeqeq: off\n></p>"), "Error eqeqeq at `a == b`\n");
    assert_eq!(unused("<!-- eslint eqeqeq: off -->", Linter::lint_template), "");
}

#[test]
fn checks_the_code_of_typescript_files() {
    let config = r#"{ "rules": {
        "@angular-eslint/prefer-inject": "warn",
        "@typescript-eslint/naming-convention": ["error", { "selector": "variable", "format": ["camelCase"] }],
        "eslint/max-len": ["error", 60],
        "eslint/no-restricted-syntax": ["error", "AwaitExpression", "Program"],
        "no-restricted-syntax": ["error", "Element[name='b']"]
    } }"#;
    let linter = Linter::new(Config::from_json(config).unwrap());
    let report = |source: &str| {
        format!("{source}\n=>\n{}", describe(source, &linter.lint_component(source)))
    };
    insta::assert_snapshot!(
        [
            "const A_B = await c;",
            "@Injectable() class A { constructor(private b: C) {} }",
            "@Component({ template: '<b>{{ a }}</b><p>a long line of a template, in the file</p>' }) class A {}",
            "const a = (;",
        ]
        .map(report)
        .join("\n")
    );
    assert_eq!(linter.lint_template("const A_B = await c;"), []);
}

#[test]
fn rules_without_a_plugin_leave_typescript_code_alone() {
    let config = r#"{ "options": { "reportUnusedDisableDirectives": "warn" }, "rules": {
        "max-len": ["error", 20], "angular-template/no-restricted-syntax": ["error", "Element"]
    } }"#;
    let linter = Linter::new(Config::from_json(config).unwrap());
    let cases = [
        "const a = await b('a line that is too long');",
        "@Component({ template: '<b>a</b>' }) class ANameThatIsTooLong {}",
        "@Component({ template: `\n<b>a line that is too long</b>` }) class A {}",
        // Without its prefix, the name is that of the rule for TypeScript code
        "// eslint-disable-next-line max-len\n@Component({ template: 'a line that is too long' }) class A {}",
    ];
    let report = |source: &str| {
        format!("{source}\n=>\n{}", describe(source, &linter.lint_component(source)))
    };
    insta::assert_snapshot!(cases.map(report).join("\n"));
}

#[test]
fn typescript_comments_disable_the_rules_for_code() {
    let config = r#"{ "options": { "reportUnusedDisableDirectives": "warn" }, "rules": {
        "prefer-output-emitter-ref": "error", "naming-convention": "error", "eslint/max-len": ["error", 30]
    } }"#;
    let linter = Linter::new(Config::from_json(config).unwrap());
    let cases = [
        "// eslint-disable-next-line\nconst A_b = 1;",
        "// eslint-disable-next-line @typescript-eslint/naming-convention\nconst A_b = 1;",
        "// oxlint-disable-next-line typescript/naming-convention\nconst A_b = 1;",
        "// oxlint-disable-next-line angular-template/naming-convention\nconst A_b = 1;",
        "const a = 'a line that is too long'; // eslint-disable-line max-len",
        "class A { /* eslint-disable-next-line @angular-eslint/prefer-output-emitter-ref */\n @Output() a = b; }",
        // Without its plugin, it is not the name ESLint has
        "// eslint-disable-next-line naming-convention\nconst A_b = 1;",
        // Used, unused, and of a rule that is not enabled here
        "/* eslint-disable @typescript-eslint/naming-convention, max-len, no-undef-init */\nconst A_b = 1;",
    ];
    let reports = cases.map(|source| {
        let messages = linter.lint_component(source).into_iter().map(|it| it.message);
        format!("{source}\n=> {}\n", messages.collect::<Vec<_>>().join("\n   "))
    });
    insta::assert_snapshot!(reports.join("\n"));
}

#[test]
fn reports_what_it_cannot_check() {
    assert_eq!(lint("@if (a) {"), "Error syntax at `@`\n");
    assert_eq!(
        lint("{{ 1.5.2 }}{{ c == d }}"),
        "Warning unchecked at `1.5.2`\nError eqeqeq at `c == d`\n"
    );
}

#[test]
fn names_the_unknown_block_before_a_brace() {
    let report = |source: &str| {
        let diagnostics = linter().lint_template(source);
        let [only] = diagnostics.as_slice() else { panic!("{diagnostics:?}") };
        (only.message.clone(), only.span.slice(source).to_owned())
    };
    for (source, message, span) in [
        ("@foo {}", "Unrecognized block @foo.", "@foo {"),
        ("<p>@foo (a; (b)) { {{ c }} }</p>", "Unrecognized block @foo.", "@foo (a; (b)) {"),
        ("a @foo bar\n{ b }", "Unrecognized block @foo bar.", "@foo bar\n{"),
        ("@iffy {}", "Unrecognized block @iffy.", "@iffy {"),
        ("me@foo.com {}", "invalid ICU message", "{"),
        ("me@foo {}", "invalid ICU message", "{"),
        ("@ {}", "invalid ICU message", "{"),
        ("(a) {}", "invalid ICU message", "{"),
        ("{ a }", "invalid ICU message", "{"),
        ("{ n, plural }", "invalid ICU message", "{"),
    ] {
        assert_eq!(report(source), (message.to_owned(), span.to_owned()), "{source}");
    }
}

#[test]
fn refuses_expressions_the_compiler_does_not_read() {
    for (source, expected) in [
        ("{{ a. }}", "Error syntax at `a.`\n"),
        ("{{ a b }}", "Error syntax at `b`\n"),
        ("{{ a | }}", "Error syntax at `a |`\n"),
        ("<p title=\"{{ a. }}\"></p>", "Error syntax at `a.`\n"),
        ("<p [x]=\"a = b\"></p>", "Error syntax at `=`\n"),
        ("<p (x)=\"a | b\"></p>", "Error syntax at `|`\n"),
        ("<p *x=\"let a of b |\"></p>", "Error syntax at `let a of b |`\n"),
        ("@if (a b) {}", "Error syntax at `b`\n"),
        ("@for (a of b c; track a) {}", "Error syntax at `c`\n"),
        ("@let a = b c;", "Error syntax at `c`\n"),
        ("{n, plural, =0 {{{ a b }}}}", "Error syntax at `b`\n"),
    ] {
        assert_eq!(lint(source), expected, "{source}");
    }
    assert_eq!(linter().lint_template("{{ }}").len(), 1);
}

/// angular-eslint does not look into them.
#[test]
fn no_rule_checks_icu_messages() {
    // It counts characters, whatever they are
    let rules = crate::rules::all().filter(|rule| rule.name != "max-len");
    let names = rules.map(|rule| format!(r#""{}": "error""#, rule.name));
    let config = format!(r#"{{ "rules": {{ {} }} }}"#, names.collect::<Vec<_>>().join(", "));
    let linter = Linter::new(Config::from_json(&config).unwrap());
    let faults = "<img src=\"a\"><button (click)=\"b(c == !(d | async))\"><h1></h1></button>\
                  <a href=\"e {{ f == g }}\" style=\"h\"></a>{{ i() + 'j' }}<p *ngIf=\"k\" ([l])=\"m n\"></p>";
    let lint = |source: &str| describe(source, &linter.lint_template(source));
    let message = format!("<p i18n=\"a@@b\">{{n, plural, =0 {{{faults}}} other {{{faults}}}}}</p>");
    assert_eq!(lint(&message), "");
    assert_eq!(lint(faults).lines().filter(|line| line.contains("alt-text")).count(), 1);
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
        ("", r#"'<p title="{{ a == \'b\' }}">\n{{ "é" == c }}</p>'"#),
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
    let is_for_templates = |rule: &&RuleDefinition| rule.plugin == Plugin::Template;
    let names = crate::rules::all()
        .filter(is_for_templates)
        .map(|rule| format!(r#""{}": "error""#, rule.name));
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
fn rules_read_keys_written_as_template_literals() {
    let config = r#"{ "rules": {
        "no-multi-token-class-key": "error",
        "prefer-class-binding": "error"
    } }"#;
    let linter = Linter::new(Config::from_json(config).unwrap());
    let source = "<p [class]=\"{ `a b`: c }\"></p><p [ngClass]=\"{ `a b`: c }\"></p>";
    let report = describe(source, &linter.lint_template(source));
    assert_eq!(report, "Error no-multi-token-class-key at ``a b``\n");
}

#[test]
fn rules_run_next_to_an_unknown_value_when_a_tag_or_an_expression_is_enough() {
    let cases = [
        ("no-any", "{{ $any(a) }}"),
        ("no-duplicate-attributes", "<p id='a' id='b'></p>"),
        ("no-inline-styles", "<p style='top: 0'></p>"),
        ("no-multi-token-class-key", "<p [class]=\"{ 'a b': c }\"></p>"),
        ("no-non-null-assertion", "{{ a! }}"),
        ("no-outerhtml", "<p [outerHTML]='a'></p>"),
        ("no-positive-tabindex", "<p tabindex='1'></p>"),
        ("prefer-class-binding", "<p [ngClass]='a'></p>"),
        ("prefer-ngsrc", "<img src='a.png'>"),
        ("prefer-style-binding", "<p [ngStyle]='a'></p>"),
        ("use-track-by-function", "<p *ngFor='let a of b'></p>"),
    ];
    for (rule, template) in cases {
        let config =
            format!(r#"{{ "rules": {{ "{rule}": "error", "prefer-control-flow": "off" }} }}"#);
        let report = lint_inline(&config, "", &format!("`${{x}}{template}`"));
        assert!(report.contains(&format!("Error {rule} at")), "{rule}: {report}");
    }
    // The value may be what is between the tags, or in the block
    for (rule, template) in [
        ("prefer-self-closing-tags", "<app-a>${x}</app-a>"),
        ("no-empty-control-flow", "@if (a) {${x}}"),
        ("no-nested-tags", "<p>${x}<p></p></p>"),
    ] {
        let config = format!(r#"{{ "rules": {{ "{rule}": "error" }} }}"#);
        let report = lint_inline(&config, "", &format!("`{template}`"));
        assert_eq!(report, "Warning unchecked at `${x}`\n", "{rule}");
    }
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
    assert_eq!(linter.lint_template_at(Path::new("src/index.html"), source), []);
    assert_eq!(linter.lint_template_at(Path::new("app.component.html"), source).len(), 1);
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
    let names = crate::rules::all().map(|rule| format!("\"{}\": \"error\"", rule.name));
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

/// Editors lint at any moment.
#[test]
fn takes_code_cut_anywhere() {
    let examples = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples");
    let rules = crate::rules::all().map(|it| format!(r#""{}": "error""#, it.name));
    let rules = rules.collect::<Vec<_>>().join(", ");
    let linter =
        Linter::new(Config::from_json(&format!(r#"{{ "rules": {{ {rules} }} }}"#)).unwrap());
    for (name, is_component) in
        [("counter.component.ts", true), ("reading-list.html", false), ("weather.html", false)]
    {
        let source = std::fs::read_to_string(examples.join(name)).unwrap();
        for (end, _) in source.char_indices() {
            let source = &source[..end];
            let diagnostics = if is_component {
                linter.lint_component(source)
            } else {
                linter.lint_template(source)
            };
            for Diagnostic { rule, span, .. } in diagnostics {
                assert!(span.end as usize <= end, "{rule} goes past the end of {source}");
            }
        }
    }
}
