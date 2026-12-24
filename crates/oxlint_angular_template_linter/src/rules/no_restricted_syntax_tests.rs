//! Compared with ESLint 10.17.0 on angular-eslint's parser.

use super::super::tests::{assert_valid, invalid, only, refused};

const RULE: &str = "no-restricted-syntax";

#[test]
fn reports_the_nodes_selectors_match() {
    let config = only(
        RULE,
        r#", "Element[name='marquee']",
            { "selector": "TextAttribute[name=/^on/i]", "message": "Bind the event." },
            "BoundAttribute[name='title'] > * > :matches(LiteralPrimitive, TemplateLiteral)",
            "Element[name='table']:not(:has(> Element[name='caption']))",
            "ForLoopBlock ForLoopBlock, BindingPipe[name='async'] BindingPipe[name='async']",
            "Text[value=/lorem/i]""#,
    );
    assert_valid(
        &config,
        &[
            "",
            r#"<p on="{{ a }}" [title]="b" (click)="'c'">{{ 'lorem' }}</p>"#,
            "<table><caption>a</caption></table>",
            "@for (a of b; track a) {} @for (c of d; track c) {}",
            "{n, plural, =0 {<marquee>lorem</marquee>}}",
        ],
    );
    insta::assert_snapshot!(invalid(
        &config,
        &[
            r#"<marquee onclick="a()">b</marquee>"#,
            r#"<p [title]="'a'" *ngIf="b"></p><p [title]="c ? 'd' : 'e'"></p>"#,
            r#"<p [title]="`a${b}`"></p>"#,
            "<table><tr><caption>a</caption></tr></table>",
            "@for (a of b; track a) { @for (c of a; track c) {} }",
            "{{ (a | async)?.b | c: (d | async) | async }}",
            "<p>\n  Lorem {{ a }}</p><p>\n  Lorem &amp; ipsum</p>",
        ],
    ));
}

#[test]
fn names_nodes_as_angular_eslint() {
    let selectors = [
        "Template[tagName='li'] > BoundAttribute[name='ngForTrackBy']",
        "BoundEvent[name='resize'][target='window']",
        "BoundAttribute[name='width']",
        "BoundEvent[name='valueChange']",
        "Element[name=':svg:rect']",
        "Content[selector='*']",
        "Template[tagName='ng-template']",
        "IfBlock > IfBlockBranch > Text[value='b']",
        "SwitchBlockCaseGroup:has(> SwitchBlockCase > * > LiteralPrimitive[value=1])",
        "DeferredBlock > DeferredBlockPlaceholder",
        "LetDeclaration[name='c'] > ASTWithSource > Binary[operation='+']",
        "Chain > Binary[operation='=']",
        "PropertyRead[name='d'] > ThisReceiver",
        "LiteralPrimitive[value=null]",
    ];
    let config = only(
        RULE,
        &format!(", {}", serde_json::to_string(&selectors).unwrap().trim_matches(['[', ']'])),
    );
    insta::assert_snapshot!(invalid(
        &config,
        &[
            r#"<li *ngFor="let a of b; trackBy: c"></li>"#,
            r#"<p (window:resize)="a = 1; b()" [style.width.px]="this.d" [(value)]="null"></p>"#,
            "<svg><rect/></svg><ng-content/><ng-template/>",
            "@if (a) {a} @else {b} @switch (a) { @case (1) @case (2) {} @default {} }",
            "@defer {a} @placeholder {b} @let c = 1 + 2;",
        ],
    ));
}

#[test]
fn reads_names_typescript_reserves_as_properties() {
    let config = only(RULE, r#", "PropertyRead", "Call > PropertyRead > ImplicitReceiver""#);
    insta::assert_snapshot!(invalid(
        &config,
        &[r#"<p (a)="export()"></p>"#, "{{ class }}", "{{ { new } }}", "{{ this.delete }}"],
    ));
}

#[test]
fn refuses_other_options() {
    insta::assert_snapshot!(refused(
        RULE,
        &[
            "1",
            r#"{ "message": "a" }"#,
            r#"{ "selector": "Text", "messages": "a" }"#,
            r#""Text", "Element + Element""#,
            r#""CallExpression""#,
            r#""CallExpresion""#,
            r#""Element:first-child""#,
        ],
    ));
}
