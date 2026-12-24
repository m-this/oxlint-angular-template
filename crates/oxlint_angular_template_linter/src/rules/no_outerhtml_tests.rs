//! The cases of angular-eslint 22.9.0.

use super::super::tests::{assert_valid, invalid, only};

const VALID_DEFAULT: &[&str] = &[
    r#"<div [innerHTML]="html"></div>"#,
    r#"<my-component [outerHTML]="html"></my-component>"#,
    r#"<img [src]="url" />"#,
    r#"<div [class.active]="isActive"></div>"#,
];

#[test]
fn accepts_default() {
    assert_valid(&only("no-outerhtml", ""), VALID_DEFAULT);
}

const INVALID_DEFAULT: &[&str] = &[
    r#"<div [outerHTML]="html"></div>"#,
    r#"<p bind-outerHTML="html">lib works!</p>"#,
    r#"<div outerHTML="static"></div>"#,
    r#"@if (condition) {
  <span [outerHTML]="html"></span>
}"#,
];

#[test]
fn reports_default() {
    insta::assert_snapshot!(invalid(&only("no-outerhtml", ""), INVALID_DEFAULT));
}
