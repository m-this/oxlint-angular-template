use std::fmt::Write as _;

use oxlint_angular_template_syntax::{Allocator, Template};

fn check(source: &str) -> String {
    let allocator = Allocator::default();
    let template = Template::parse(&allocator, source).unwrap();
    let mut report = String::new();
    for refusal in super::check(&template) {
        writeln!(report, "  {} at `{}`", refusal.message, refusal.span.slice(source)).unwrap();
    }
    report
}

/// The compiler's version 22.3.4 accepts them.
#[test]
fn accepts_what_the_compiler_does() {
    for source in [
        "<p i18n><b>a</b></p><p i18n>b</p>",
        "<p i18n></p>",
        "<p i18n><b i18n></b></p>",
        "<p i18n><!-- a --></p>",
        r#"<p i18n-title title="a" i18n>b<i i18n-title title="c"></i></p>"#,
        "<p i18n>{a, plural, =0 {<b i18n>c</b>} other {d}}</p>",
        "<p i18n><b i18n><!-- a --></b></p>",
        r#"<p ngNonBindable><b *a *b (c)="" #d-e></b>@if {}</p>"#,
        r#"<ng-template let-a let-b="c" #d></ng-template>"#,
        "<p #a></p><p #a></p>",
        r#"<ng-container [a]="b" *ngIf="c"></ng-container>"#,
        r#"<p [(a)]="b.c"></p>"#,
        r#"<p [(a)]="b[c]!"></p>"#,
        r#"<p [(a)]="$any(b)"></p>"#,
        r#"<p [(a)]="this.b"></p>"#,
        r#"<p [(a)]="class"></p>"#,
        r#"<p (a)="b(); "></p>"#,
        r#"<p [a]="" [b]></p>"#,
        "@if (a; as b) {} @else if (c; as d) {} @else {}",
        "@if (a) {} <!-- b --> @else {}",
        "@for (a of b; track a.id; let i = $index, o = $odd; let c = $count) {} @empty {}",
        "@for ((a of b); track $index) {}",
        "@switch (a) { <!-- b --> @case (1) {} @case (2) @case (3) {} @default {} }",
        "@switch (a) { @case (1) {} @default never; }",
        "@switch (a) { &nbsp; @case (1) {} }",
        "@defer (on idle; when a) {} @placeholder (minimum 1s) {} @loading (after 1s) {} @error {}",
        "@boundary {} @error {}",
        "@boundary {} @error (when a) {} @error {}",
        "@let a = 1;",
        "<style>@media print {}</style>",
        "<p i18n>a</p>@if (a) { <p i18n>b</p> }",
        r#"<svg:p #a [attr.b]="c"></svg:p>"#,
        "<P #aB></P>",
        "@if (a) {} &nbsp; @else {}",
        r#"<p [a]="b" attr.c="{{ d }}"></p>"#,
        "<script>@else {}</script>",
        r#"<p [a]="// b" *c="d e" (f)="g = 1; h()"></p>"#,
        "<p ngNonBindable>{{ a b }}</p><script>{{ a b }}</script>",
        r#"{n, plural, =0 {<p [a]="b c">{{ d }}</p>} other {{{ e | f }}}}"#,
        "@boundary {} @error (when a\nb) {}",
    ] {
        assert_eq!(check(source), "", "{source}");
    }
}

/// The compiler's version 22.3.4 refuses them, with the same messages.
#[test]
fn refuses_what_the_compiler_does() {
    let mut reports = String::new();
    for source in [
        "<p i18n>a <b i18n>c</b></p>",
        r#"<p i18n>@if (a) { <b i18n="x">c</b> }</p>"#,
        "<p i18n><i><b i18n>c</b><b i18n>d</b></i></p>",
        r#"<p *ngIf="a" *ngFor="let b of c"></p>"#,
        "<p let-a></p>",
        "<ng-template let-a-b></ng-template>",
        "<ng-template let-></ng-template>",
        "<p #a-b></p>",
        "<p #></p>",
        "<p #a ref-a></p>",
        r#"<ng-container [attr.a]="b"></ng-container>"#,
        r#"<ng-container attr.a="{{ b }}"></ng-container>"#,
        r#"<p (a)=""></p>"#,
        "<p (a)></p>",
        r#"<p [(a)]=""></p>"#,
        r#"<p [(a)]="b()"></p>"#,
        r#"<p [(a)]="b?.c"></p>"#,
        r#"<p [(a)]="b || c"></p>"#,
        r#"<p [(a)]="1"></p>"#,
        r#"<p [(a)]="undefined"></p>"#,
        r#"<p [(a)]="'b'"></p>"#,
        "@if {}",
        "@if (a; b) {}",
        "@if (a; as b; as c) {}",
        "@if (a; as b-c) {}",
        "@if (a) {} @else if {}",
        "@if (a) {} @else {} @else {}",
        "@if (a) {} @else {} @else if (b) {}",
        "@if (a) {} @else (b) {}",
        "@else {}",
        "<p></p>@else if (a) {}",
        "@if (a) {} b @else {}",
        "@for {}",
        "@for (a) {}",
        "@for (a in b; track a) {}",
        "@for (a of b) {}",
        "@for (a of b;) {}",
        "@for (a of b; track a; track b) {}",
        "@for (a of b; track a | c) {}",
        "@for (a of b; track) {}",
        "@for (a of b; track a; c) {}",
        "@for ($index of b; track a) {}",
        "@for (a of b; track a; let i) {}",
        "@for (a of b; track a; let i = index) {}",
        "@for (a of b; track a; let a = $index) {}",
        "@for (a of b; track a; let i = $index, i = $odd) {}",
        "@for (a of b; track a; let i-j = $index) {}",
        "@for (a of b; track a) {} @empty {} @empty {}",
        "@for (a of b; track a) {} @empty (a) {}",
        "@empty {}",
        "@switch {}",
        "@switch (a; b) {}",
        "@switch (a) { b }",
        "@switch (a) { <p></p> }",
        "@switch (a) { @if (b) {} }",
        "@switch (a) { @case {} }",
        "@switch (a) { @case (1; 2) {} }",
        "@switch (a) { @default {} @default {} }",
        "@switch (a) { @default (a) {} }",
        "@switch (a) { @default never; @case (1) {} }",
        "@case (1) {}",
        "@default {}",
        "@defer {} @placeholder {} @placeholder {}",
        "@defer {} @loading {} @loading {}",
        "@defer {} @error {} @error {}",
        "@placeholder {}",
        "@loading {}",
        "@error {}",
        "@iffy (a) {}",
        "@let a = ;",
        "@let a = // b;",
        "{{ }}",
        "{{ a. }}",
        r#"<p a="{{ b c }} {{ }}"></p>"#,
        r#"<p [a]="b; c"></p>"#,
        r#"<p (a)="b | c"></p>"#,
        r#"<p [(a)]="b | c"></p>"#,
        r#"<p [(a)]="// b"></p>"#,
        r#"<p *a="let b of c |"></p>"#,
        "@if (a b) {} @else if (c d) {}",
        "@for (a of b c; track d e) {}",
        "@switch (a b) { @case (c d) {} }",
        "@defer (when a b; prefetch when c d) {}",
        "@boundary {} @error (when a b) {}",
        "{n b, plural, =0 {a}}",
        r#"{n, plural, =0 {<p a="{{ b c }}">{{ d. }}</p>}}"#,
    ] {
        let report = check(source);
        assert_ne!(report, "", "{source}");
        writeln!(reports, "{source}\n{report}").unwrap();
    }
    insta::assert_snapshot!(reports);
}
