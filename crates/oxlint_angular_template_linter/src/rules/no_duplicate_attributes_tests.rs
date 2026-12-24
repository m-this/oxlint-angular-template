//! The cases of angular-eslint 22.9.0.

use super::super::tests::{assert_valid, invalid, only};

const VALID_DEFAULT: &[&str] = &[
    r#"<input name="foo">"#,
    r#"<input [name]="foo">"#,
    r#"<input (change)="bar()">"#,
    r#"<input [(ngModel)]="foo">"#,
    r#"<input [(ngModel)]="model" (ngModelChange)="modelChanged()">"#,
    r#"<div (@fade.start)="animationStarted($event)" (@fade.done)="animationDone($event)"></div>"#,
    r#"<div (window:keydown)="windowKeydown($event)" (document:keydown)="documentKeydown($event)" (document:keyup)="documentKeyup($event)" (keyup)="keyup($event)" (keydown)="keydown($event)"></div>"#,
    r#"<div [style.width.px]="col.width" [width]="col.width"></div>"#,
    r#"<button [class.disabled]="!enabled" [disabled]="!enabled"></button>"#,
    r#"<button [@.disabled]="!enabled" [.disabled]="!enabled"></button>"#,
    r#"<div [style.width]="col.width + 'px'" [width]="col.width"></div>"#,
];

#[test]
fn accepts_default() {
    assert_valid(&only("no-duplicate-attributes", ""), VALID_DEFAULT);
}

const INVALID_DEFAULT: &[&str] = &[
    r#"<input [name]="foo" [name]="bar">"#,
    r#"<input [name]="foo" name="bar">"#,
    r#"<input name="foo" name="bar">"#,
    r#"<input (change)="foo($event)" (change)="bar($event)">"#,
    r#"<input [(ngModel)]="model" [(ngModel)]="otherModel">"#,
    r#"<input [name]="foo" [other]="bam" [name]="bar">"#,
    r#"<input [name]="foo" [name]="bar" [name]="bam">"#,
    r#"<input [(ngModel)]="model" [name]="foo" [(ngModel)]="otherModel" name="bar">"#,
    r#"<input (@fade.start)="animationStarted($event)" (@fade.start)="animationStarted($event)">"#,
    r#"<input (window:resize)="windowResized($event)" (resize)="resize()" (window:resize)="windowResized2($event)">"#,
    r#"<div title="one" title="two"></div>"#,
    r#"<div
  title="one"
  title="two"
></div>"#,
    r#"<input
  type="text" [value]="a" [value]="b"
/>"#,
    r#"<button
  type="button" (click)="a()" (click)="b()"
></button>"#,
    r#"<input
  type="text" [(ngModel)]="a" [(ngModel)]="b"
/>"#,
    r#"<div title="one"title="two"></div>"#,
    r#"<div id=keep  title="one" title="two"></div>"#,
];

#[test]
fn reports_default() {
    insta::assert_snapshot!(invalid(&only("no-duplicate-attributes", ""), INVALID_DEFAULT));
}

const VALID_ALLOW_STYLE_PRECEDENCE_DUPLICATES_TRUE: &[&str] = &[
    r#"<div class="foo" name="bar" [class]="dynamic"></div>"#,
    r#"<div style="color: blue" [style]="styleExpression"></div>"#,
];

#[test]
fn accepts_allow_style_precedence_duplicates_true() {
    assert_valid(
        &only("no-duplicate-attributes", r#", {"allowStylePrecedenceDuplicates": true}"#),
        VALID_ALLOW_STYLE_PRECEDENCE_DUPLICATES_TRUE,
    );
}

const INVALID_ALLOW_STYLE_PRECEDENCE_DUPLICATES_TRUE: &[&str] = &[
    r#"<input class="foo" class="bar" [class]="dynamic">"#,
    r#"<input style="color: blue" [style]="styleExpression" style="width:50px">"#,
];

#[test]
fn reports_allow_style_precedence_duplicates_true() {
    insta::assert_snapshot!(invalid(
        &only("no-duplicate-attributes", r#", {"allowStylePrecedenceDuplicates": true}"#),
        INVALID_ALLOW_STYLE_PRECEDENCE_DUPLICATES_TRUE
    ));
}

const INVALID_ALLOW_TWO_WAY_DATA_BINDING_FALSE: &[&str] =
    &[r#"<input [(ngModel)]="model" (ngModelChange)="modelChanged()">"#];

#[test]
fn reports_allow_two_way_data_binding_false() {
    insta::assert_snapshot!(invalid(
        &only("no-duplicate-attributes", r#", {"allowTwoWayDataBinding": false}"#),
        INVALID_ALLOW_TWO_WAY_DATA_BINDING_FALSE
    ));
}

const INVALID_IGNORE: &[&str] =
    &[r#"<input [name]="foo" class="css-static" name="bar" [class]="dynamic">"#];

#[test]
fn reports_ignore() {
    insta::assert_snapshot!(invalid(
        &only("no-duplicate-attributes", r#", {"ignore": ["class"]}"#),
        INVALID_IGNORE
    ));
}
