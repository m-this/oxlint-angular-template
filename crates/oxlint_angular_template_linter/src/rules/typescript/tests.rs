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

const IMPORT: &str = "import { PipeTransform } from '@angular/core';\n";

#[test]
fn implements_pipe_transform() {
    let pipe = |import: &str, class: &str| format!("{import}@Pipe({{ name: 'p' }}) {class}");
    let transform = "{ transform(v: string) { return v; } }";
    let class = format!("class P {transform}");
    let fixed = format!("class P implements PipeTransform {transform}");
    for (import, fixed_import) in [
        ("", IMPORT),
        (
            "import { Pipe } from '@angular/core';\n",
            "import { Pipe, PipeTransform } from '@angular/core';\n",
        ),
        (
            "import { Pipe as Q, } from '@angular/core';\n",
            "import { Pipe as Q, PipeTransform, } from '@angular/core';\n",
        ),
        (
            "import type { A } from '@angular/core';\n",
            "import type { A, PipeTransform } from '@angular/core';\n",
        ),
        (IMPORT, IMPORT),
        (
            "import * as ng from '@angular/core';\n",
            &format!("{IMPORT}import * as ng from '@angular/core';\n"),
        ),
        ("import '@angular/core';\n", &format!("{IMPORT}import '@angular/core';\n")),
        ("\u{feff}", &format!("\u{feff}{IMPORT}")),
    ] {
        let case = (&*pipe(import, &class), &*pipe(fixed_import, &fixed));
        assert_fixes("use-pipe-transform-interface", "", &[case]);
    }
    for (class, fixed) in [
        ("class P<T> { transform() {} }", "class P<T> implements PipeTransform { transform() {} }"),
        (
            "class P extends Q { transform() {} }",
            "class P extends Q implements PipeTransform { transform() {} }",
        ),
        (
            "class P implements A, B<C> { transform() {} }",
            "class P implements A, B<C>, PipeTransform { transform() {} }",
        ),
        (
            "class P { transform = (v: string) => v; }",
            "class P implements PipeTransform { transform = (v: string) => v; }",
        ),
        (
            "class P { transform(v: null): null; transform(v: A): B { return v; } }",
            "class P implements PipeTransform { transform(v: null): null; transform(v: A): B { return v; } }",
        ),
    ] {
        let case = (&*pipe("", class), &*pipe(IMPORT, fixed));
        assert_fixes("use-pipe-transform-interface", "", &[case]);
    }
}

#[test]
fn leaves_what_could_not_implement_pipe_transform() {
    for source in [
        "@Pipe({}) class P {}",
        "@Pipe({}) class P { private transform() {} }",
        "@Pipe({}) class P { static transform() {} }",
        "@Pipe({}) class P { transform?(): void }",
        "@Pipe({}) class P { get transform() { return 1; } }",
        "@Pipe({}) class P { transform: string = f(() => 1); }",
        "@Pipe({}) class P { [transform]() {} }",
        "@Pipe({}) class P extends Q<R> { transform() {} }",
        "@Pipe({}) class P extends (Q) { transform() {} }",
        "@Pipe({}) export default class { transform() {} }",
        "#!/usr/bin/env node\n@Pipe({}) class P { transform() {} }",
        "import { PipeTransform } from './a'; @Pipe({}) class P { transform() {} }",
        "import { PipeTransform as T } from '@angular/core'; @Pipe({}) class P { transform() {} }",
        "import core from '@angular/core'; @Pipe({}) class P { transform() {} }",
        "interface PipeTransform {} @Pipe({}) class P { transform() {} }",
    ] {
        assert_fixes("use-pipe-transform-interface", "", &[(source, source)]);
    }
}

#[test]
fn implements_lifecycle_interfaces() {
    assert_fixes(
        "use-lifecycle-interface",
        "",
        &[
            (
                "@Component({}) class A { ngOnInit() {} ngOnDestroy(): void {} }",
                "import { OnInit, OnDestroy } from '@angular/core';\n\
                 @Component({}) class A implements OnInit, OnDestroy { ngOnInit() {} ngOnDestroy(): void {} }",
            ),
            (
                "import { Directive, SimpleChanges } from '@angular/core';\n\
                 @Directive() export class A { ngOnChanges(changes: SimpleChanges, b = 1) {} }",
                "import { Directive, SimpleChanges, OnChanges } from '@angular/core';\n\
                 @Directive() export class A implements OnChanges { ngOnChanges(changes: SimpleChanges, b = 1) {} }",
            ),
            (
                "import type { A } from '@angular/core';\n@Component({}) class B { ngDoCheck() {} }",
                "import { DoCheck } from '@angular/core';\nimport type { A } from '@angular/core';\n\
                 @Component({}) class B implements DoCheck { ngDoCheck() {} }",
            ),
        ],
    );
    for source in [
        "@Component({}) class A { ngOnInit(a: string) {} }",
        "@Component({}) class A { protected ngOnInit() {} }",
        "@Component({}) class A { #ngOnInit() {} }",
        "@Component({}) class A { static ngOnInit() {} }",
        "@Component({}) class A { ngOnChanges(changes: string) {} }",
        "@Component({}) class A { ngOnChanges(changes = 1) {} }",
        "@Component({}) class A { ngOnChanges({ a }) {} }",
        "@Component({}) class A { ngOnChanges(changes: SimpleChanges, b: string) {} }",
        "function f<OnInit>() {} @Component({}) class A { ngOnInit() {} }",
    ] {
        assert_fixes("use-lifecycle-interface", "", &[(source, source)]);
    }
}

#[test]
fn removes_an_alias_that_repeats_the_name() {
    let in_class =
        |member: &str| format!("@Directive({{ selector: '[a]' }}) class A {{ {member} }}");
    for (rule, member, fixed) in [
        ("no-input-rename", "@Input('a') a = 1;", "@Input() a = 1;"),
        ("no-input-rename", "@Input(`a`) set a(v) {}", "@Input() set a(v) {}"),
        ("no-input-rename", "@Input({ alias: 'a' }) a = 1;", "@Input() a = 1;"),
        (
            "no-input-rename",
            "@Input({ alias: 'a', required: true }) a = 1;",
            "@Input({ required: true }) a = 1;",
        ),
        (
            "no-input-rename",
            "@Input({ required: true, alias: 'a', }) a = 1;",
            "@Input({ required: true, }) a = 1;",
        ),
        ("no-input-rename", "a = input(0, { alias: 'a' });", "a = input(0);"),
        ("no-input-rename", "a = input.required<A>({ alias: 'a' });", "a = input.required<A>();"),
        ("no-output-rename", "@Output('a') a = b;", "@Output() a = b;"),
        ("no-output-rename", "a = output({ alias: 'a' });", "a = output();"),
    ] {
        assert_fixes(rule, "", &[(&in_class(member), &in_class(fixed))]);
    }
    for (rule, member) in [
        ("no-input-rename", "@Input('a',) a = 1;"),
        ("no-input-rename", "@Input(`a${b}`) a = 1;"),
        ("no-input-rename", "a = input<A>(undefined, { alias: 'a' });"),
        ("no-input-rename", "a = input({ alias: 'a' });"),
        ("no-input-rename", "a = input((0), { alias: 'a' });"),
        ("no-input-rename", "@Input({ alias: 'a' as const }) a = 1;"),
        ("no-output-rename", "@Output(f('a')) a = b;"),
        ("no-output-rename", "@Output('c') a = b;"),
    ] {
        let source = in_class(member);
        assert_fixes(rule, "", &[(&source, &source)]);
    }
    for (rule, name) in [("no-input-rename", "inputs"), ("no-output-rename", "outputs")] {
        let source = format!("@Component({{ {name}: [\"a: a\", `b:b`] }}) class A {{}}");
        let fixed = format!("@Component({{ {name}: ['a', `b`] }}) class A {{}}");
        assert_fixes(rule, "", &[(&source, &fixed)]);
    }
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
