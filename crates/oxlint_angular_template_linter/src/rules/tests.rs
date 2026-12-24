use std::fmt::Write as _;

use crate::{Config, Linter};

fn lint(config: &str, source: &str) -> String {
    let linter = Linter::new(Config::from_json(config).unwrap());
    let mut report = String::new();
    for diagnostic in linter.lint_template(source) {
        writeln!(
            report,
            "{} {:?}\n  at `{}`",
            diagnostic.rule,
            diagnostic.message,
            diagnostic.span.slice(source)
        )
        .unwrap();
    }
    report
}

pub(super) fn only(rule: &str, options: &str) -> String {
    let rules = super::ALL.iter().map(|definition| {
        let level = if definition.name == rule { "error" } else { "off" };
        format!(
            r#""{}": ["{level}"{}]"#,
            definition.name,
            if level == "error" { options } else { "" }
        )
    });
    format!(r#"{{ "rules": {{ {} }} }}"#, rules.collect::<Vec<_>>().join(", "))
}

pub(super) fn assert_valid(config: &str, sources: &[&str]) {
    for source in sources {
        assert_eq!(lint(config, source), "", "{source}");
    }
}

/// Each source with what is reported in it.
pub(super) fn invalid(config: &str, sources: &[&str]) -> String {
    let mut reports = String::new();
    for source in sources {
        let report = lint(config, source);
        assert_ne!(report, "", "{source}");
        writeln!(reports, "{source}\n{report}").unwrap();
    }
    reports
}

/// Each set of options with why it is refused.
pub(super) fn refused(rule: &str, options: &[&str]) -> String {
    let mut errors = String::new();
    for options in options {
        let error = Config::from_json(&only(rule, &format!(", {options}"))).unwrap_err();
        writeln!(errors, "{options}\n=> {error}").unwrap();
    }
    errors
}

#[test]
fn banana_in_box() {
    let config = only("banana-in-box", "");
    assert_valid(
        &config,
        &[
            r#"<input [(ngModel)]="name">"#,
            r#"<input (ngModelChange)="set($event)">"#,
            r#"<input [ngModel]="name" bindon-value="name">"#,
            r#"<p title="([ngModel])">([ngModel])</p>"#,
        ],
    );
    insta::assert_snapshot!(invalid(
        &config,
        &[
            r#"<input ([ngModel])="name">"#,
            r#"@if (open) { <app-field ([value])="value" ([error])="error" /> }"#,
        ],
    ));
}

#[test]
fn button_has_type() {
    let config = only("button-has-type", "");
    assert_valid(
        &config,
        &[
            r#"<button type="button"></button>"#,
            r#"<BUTTON type="submit"></BUTTON>"#,
            r#"<button [type]="kind"></button>"#,
            r#"<button [attr.type]="'reset'"></button>"#,
            r#"<button type="{{ kind }}"></button>"#,
            r#"<button [type]="'other' | translate"></button>"#,
            r#"<app-button></app-button><input type="other">"#,
        ],
    );
    insta::assert_snapshot!(invalid(
        &config,
        &[
            "<button>Save</button>",
            r#"<button (click)="save()" class="type">Save</button>"#,
            r#"<button type="link"></button>"#,
            "<button type></button>",
            r#"<button [type]="'link'"></button>"#,
            r#"<button [class.type]="on"></button>"#,
        ],
    ));
}

#[test]
fn button_has_type_ignores_directives() {
    let config = only("button-has-type", r#", { "ignoreWithDirectives": ["appButton"] }"#);
    assert_valid(&config, &["<button appButton></button>", r#"<button [appButton]="x"></button>"#]);
    insta::assert_snapshot!(invalid(
        &config,
        &["<button appOther></button>", r#"<button appButton type="link"></button>"#],
    ));
}

#[test]
fn button_has_type_ignores_directives_by_regular_expression() {
    let config = only("button-has-type", r#", { "ignoreWithDirectives": ["/^tui/", "/BAR$/i"] }"#);
    assert_valid(
        &config,
        &[
            "<button tuiButton></button>",
            r#"<button [tuiOption]="option"></button>"#,
            "<button toolbar></button>",
        ],
    );
    for source in ["<button myButton></button>", "<button myTui></button>"] {
        assert_ne!(lint(&config, source), "", "{source}");
    }
    let exact = only("button-has-type", r#", { "ignoreWithDirectives": ["tui"] }"#);
    assert_ne!(lint(&exact, "<button tuiButton></button>"), "");
}

#[test]
fn eqeqeq() {
    let config = only("eqeqeq", "");
    assert_valid(
        &config,
        &[
            "{{ a === b }}",
            r#"<p [hidden]="a !== b"></p>"#,
            "{{ 'a == b' }}",
            "<p>a == b</p>",
            "{{ a >= b }}",
        ],
    );
    insta::assert_snapshot!(invalid(
        &config,
        &[
            "{{ a == b }}",
            r#"<p [hidden]="a != null && (b | json) == 'x'"></p>"#,
            r#"<p (click)="open = kind == 1; close()"></p>"#,
            r#"<p *ngIf="a == 1; else other"></p>"#,
            r#"<p title="Hi {{ a == b ? 'x' : 'y' }}"></p>"#,
            r#"<p [title]="a &amp;&amp; b == &quot;c&quot;"></p>"#,
            "@if (a == 1) {} @else if (b != 2) {}",
            "@for (item of items; track item.id == 1) {}",
            "@switch (a == b) { @case (c == d) {} }",
            "@let same = a == b;",
            "@defer (when a == b) {}",
            "{{ value | slice:0:(max == 1 ? 1 : 2) }}",
            "{{ a ? b : c == d | date:'short' }}",
        ],
    ));
}

#[test]
fn eqeqeq_allows_null_or_undefined() {
    let config = only("eqeqeq", r#", { "allowNullOrUndefined": true }"#);
    assert_valid(&config, &["{{ a == null }}", "{{ undefined != (a | async) }}"]);
    insta::assert_snapshot!(invalid(&config, &["{{ a == null || a == 0 }}", "{{ a == 'null' }}"]));
}

#[test]
fn no_negated_async() {
    let config = only("no-negated-async", "");
    assert_valid(
        &config,
        &[
            "{{ (a | async) === false }}",
            "{{ !!(a | async) }}",
            "{{ !(a | async | isEmpty) }}",
            "{{ !(a | other) }}",
            "{{ !a | other }}",
            "{{ !f(a | async) }}",
            "{{ !(a | async).b }}",
            "{{ !a && (b | async) }}",
        ],
    );
    insta::assert_snapshot!(invalid(
        &config,
        &[
            "{{ !(a | async) }}",
            r#"<p *ngIf="!(a$ | async); else other"></p>"#,
            "@if (b ?? !(a | map:f | async)) {}",
            "@if (b ? !(a | async) : c) {}",
            r#"<p [hidden]="!a | async"></p>"#,
            "{{ value | pad:!(a | async) }}",
        ],
    ));
}

#[test]
fn prefer_control_flow() {
    let config = only("prefer-control-flow", "");
    assert_valid(
        &config,
        &[
            "@if (a) {} @for (b of c; track b) {} @switch (d) { @case (1) {} }",
            r#"<p *appShow="a; of b"></p>"#,
            r#"<p [ngClass]="a" [ngIfOther]="b"></p>"#,
        ],
    );
    insta::assert_snapshot!(invalid(
        &config,
        &[
            r#"<p *ngIf="a"></p>"#,
            r#"<p *ngIf="a as b; else c"></p>"#,
            r#"<li *ngFor="let item of items | async; trackBy: byId"></li>"#,
            r#"<ng-template [ngIf]="a"></ng-template>"#,
            r#"<ng-template ngFor let-item [ngForOf]="items"></ng-template>"#,
            r#"<p [ngSwitch]="a"><b *ngSwitchCase="1"></b></p>"#,
        ],
    ));
}

#[test]
fn no_interpolation_in_attributes() {
    let config = only("no-interpolation-in-attributes", "");
    assert_valid(
        &config,
        &[
            r#"<img [src]="photo" alt="Front door">"#,
            r#"<p title="{ braces }">{{ text }}</p>"#,
            r#"<div ngNonBindable><p title="{{ a }}"></p></div>"#,
        ],
    );
    insta::assert_snapshot!(invalid(
        &config,
        &[
            r#"<img src="{{ photo }}">"#,
            r#"<a href="/users/{{ id }}/{{ tab }}">Profile</a>"#,
            "<p class='{{ kind | lowercase }}'></p>",
            r#"@if (open) { <app-card heading=" {{ title }}" /> }"#,
        ],
    ));
}

#[test]
fn no_interpolation_in_attributes_allows_substrings() {
    let config =
        only("no-interpolation-in-attributes", r#", { "allowSubstringInterpolation": true }"#);
    assert_valid(
        &config,
        &[r#"<a href="/users/{{ id }}"></a>"#, r#"<p title="{{ first }} {{ last }}"></p>"#],
    );
    insta::assert_snapshot!(invalid(
        &config,
        &[r#"<img src="{{ photo }}">"#, r#"<img src="{{ base }}{{ path }}">"#],
    ));
}

#[test]
fn prefer_at_else() {
    let config = only("prefer-at-else", "");
    assert_valid(
        &config,
        &[
            "@if (ready) { a } @else { b }",
            "@if (ready) { a } @if (ready) { b }",
            "@if (ready) { a } @if (!done) { b }",
            "@if (ready) { a } <hr> @if (!ready) { b }",
            "@if (ready) { a } text @if (!ready) { b }",
            "@if (ready) { a } {{ text }} @if (!ready) { b }",
            "@if (ready) { a } @else if (late) { b } @if (!ready) { c }",
            "@if (ready) { a } @if (!ready) { b } @else if (late) { c }",
            "@if (ready) { @if (!ready) { a } }",
            "@if (size < 3) { a } @if (size > 3) { b }",
            "@if (a.length === 0) { a } @if (b.length > 0) { b }",
            "@if (a.length === 1) { a } @if (a.length > 0) { b }",
            "@if (a | async) { a } @if (!a) { b }",
            "@if (load(a | async)) { a } @if (!load(a)) { b }",
            "@if (a?.b) { a } @if (!a.b) { b }",
        ],
    );
    insta::assert_snapshot!(invalid(
        &config,
        &[
            "@if (ready) { a } @if (!ready) { b }",
            "@if (!this.ready()) { a }\n<!-- comment -->\n@if (ready()) { b }",
            "@if (ready) { a } @else { b } @if (!ready) { c } @else { d }",
            "@if (size < 3) { a } @if (size >= 3) { b }",
            "@if (kind === 'x') { a } @if (kind !== 'x') { b }",
            "@if (user?.names[0]) { a } @if (!user?.names[0]) { b }",
            "@if (items.length === 0) { a } @if (items.length > 0) { b }",
            "@if (0 < items().length) { a } @if (0 == items().length) { b }",
            "<p>@if (on; as x) { a } @if (!on) { b } @if (on) { c }</p>",
        ],
    ));
}

#[test]
fn prefer_contextual_for_variables() {
    let config = only("prefer-contextual-for-variables", "");
    assert_valid(
        &config,
        &[
            "@for (item of items; track $index) { {{ $index }} {{ $first }} {{ $count }} }",
            "@for (row of rows; track row; let r = $index) { @for (c of row; track c) { {{ r }} } }",
            "@for (row of rows; track row) { @for (c of row; track c; let i = $index) { {{ i }} } }",
            "@for (a of b; track a) {} @empty { @for (c of d; track c; let i = $index) {} }",
            "{{ $index === 0 }} {{ items.length }}",
            "@for (item of items; track item) { {{ others.length }} {{ items?.length }} }",
            "@for (item of items | async; track item) { {{ items.length }} }",
            "@for (item of items; track item) { {{ $index % 2 }} {{ $index === 1 }} }",
            "@for (item of items; track item) { {{ this.$index === 0 }} {{ $index % 3 === 0 }} }",
            "@for (item of items; track item) { @if ($index % 2 | odd) {} }",
            "@for (item of items; track item) { {{ ($index % 2 | odd) === 0 }} }",
            "@for (item of items; track item) {} {{ $index === 0 }}",
        ],
    );
    insta::assert_snapshot!(invalid(
        &config,
        &[
            "@for (item of items; track item; let i = $index, last = $last) { {{ i }} }",
            "@for (item of items; track item; let i = $index; let n = $count) { {{ i }} }",
            "@for (item of list.items; track item) { {{ this.list.items.length }} }",
            "@for (item of items; track item) { {{ $index === 0 }} {{ 0 != $index }} {{ $index > 0 }} }",
            "@for (item of items; track item) { {{ $index === $count - 1 }} {{ $count > 1 + $index }} }",
            "@for (item of items; track item) { {{ $index % 2 == 0 }} {{ 1 === ($index % 2) }} }",
            "@for (item of items; track item) { {{ !$odd }} {{ !$even }} {{ !($index % 2) }} }",
            "@for (item of items; track item) { @if ($index % 2) {} @else if (a && $index % 2) {} }",
            r#"@for (item of items; track item) { <p [class.odd]="$index % 2 ? on : off"></p> }"#,
            "@for (a of b; track a) { @for (c of d; track c) { {{ b.length + d.length }} } {{ b.length }} }",
        ],
    ));
}

#[test]
fn prefer_contextual_for_variables_allows_aliases() {
    let config = only(
        "prefer-contextual-for-variables",
        r#", { "allowedAliases": { "$index": ["i", "position"] } }"#,
    );
    assert_valid(
        &config,
        &[
            "@for (item of items; track item; let i = $index) { {{ i }} }",
            "@for (item of items; track item; let position = $index) { {{ position }} }",
        ],
    );
    insta::assert_snapshot!(invalid(
        &config,
        &["@for (item of items; track item; let i = $count, n = $index) { {{ i }} }"],
    ));
}

#[test]
fn prefer_static_string_properties() {
    let config = only("prefer-static-string-properties", "");
    assert_valid(
        &config,
        &[
            r#"<app-card heading="Total" />"#,
            r#"<app-card [heading]="heading" [size]="3" [open]="true" />"#,
            r#"<app-card [heading]="'Total' | translate" />"#,
            r#"<app-card [heading]="'Total ' + count" />"#,
            r#"<p [class.on]="'yes'" [style.color]="'red'" [attr.role]="'note'"></p>"#,
            r#"<p [innerHTML]="'&lt;b>'" [textContent]="'a'"></p>"#,
            r#"<p *appShow="'always'" (click)="'a'"></p>"#,
        ],
    );
    insta::assert_snapshot!(invalid(
        &config,
        &[
            r#"<app-card [heading]="'Total'" />"#,
            r#"<app-card bind-heading=' "Total" ' />"#,
            r#"<ng-template [appShow]="''"></ng-template>"#,
        ],
    ));
}

#[test]
fn prefer_static_string_properties_ignores_names() {
    let config = only("prefer-static-string-properties", r#", { "ignore": ["heading"] }"#);
    assert_valid(&config, &[r#"<app-card [heading]="'Total'" />"#]);
    insta::assert_snapshot!(invalid(&config, &[r#"<app-card [footer]="'Total'" />"#]));
}

#[test]
fn require_switch_default() {
    let config = only("require-switch-default", "");
    assert_valid(
        &config,
        &[
            "@switch (kind) { @case (1) { a } @default { b } }",
            "@switch (kind) { @case (1) { a } @default never; }",
            "@switch (kind) { @case (1) @default { a } }",
            "@if (kind) { a }",
        ],
    );
    insta::assert_snapshot!(invalid(
        &config,
        &[
            "@switch (kind) { @case (1) { a } @case (2) { b } }",
            "@switch (kind) {}",
            "@switch (a) { @case (1) { @switch (b) { @default { c } } } }",
        ],
    ));
}
