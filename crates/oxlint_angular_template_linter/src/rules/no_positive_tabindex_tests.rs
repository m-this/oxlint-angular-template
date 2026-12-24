//! The cases of angular-eslint 22.9.0.

use super::super::tests::{assert_valid, invalid, only};

const VALID_DEFAULT: &[&str] = &[
    "<span></span>",
    r#"<span id="2"></span>"#,
    "<span tabindex></span>",
    r#"<span tabindex="-1"></span>"#,
    r#"<span tabindex="0"></span>"#,
    r#"<span [attr.tabindex]="-1"></span>"#,
    r#"<span [attr.tabindex]="0"></span>"#,
    r#"<span [attr.tabindex]="tabIndex"></span>"#,
    r#"<span [attr.tabindex]="null"></span>"#,
    r#"<span [attr.tabindex]="undefined"></span>"#,
    r#"<app-test [tabindex]="1"></app-test>"#,
];

#[test]
fn accepts_default() {
    assert_valid(&only("no-positive-tabindex", ""), VALID_DEFAULT);
}

const INVALID_DEFAULT: &[&str] = &[
    r#"<div tabindex="5"></div>"#,
    r#"<DIV tabindex="5"></DIV>"#,
    r#"<div [attr.tabindex]="21"></div>"#,
];

#[test]
fn reports_default() {
    insta::assert_snapshot!(invalid(&only("no-positive-tabindex", ""), INVALID_DEFAULT));
}
