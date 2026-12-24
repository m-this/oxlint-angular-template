//! The cases of angular-eslint 22.9.0.

use super::super::tests::{assert_valid, invalid, only};

const VALID_DEFAULT: &[&str] = &[
    "{{ name }}",
    "{{ user.name }}",
    r#"<button (click)="handleClick(name.toLowerCase())">Click</button>"#,
    r#"<button (change)="onChange(value.toUpperCase())">Change</button>"#,
    "{{ name | lowercase }}",
    "{{ name | uppercase }}",
    "{{ title | titlecase }}",
    "{{ getValue() }}",
    "{{ items.push(item) }}",
    r#"{{ text.includes("test") }}"#,
];

#[test]
fn accepts_default() {
    assert_valid(&only("prefer-built-in-pipes", ""), VALID_DEFAULT);
}

const INVALID_DEFAULT: &[&str] = &[
    "{{ name.toLowerCase() }}",
    "{{ title.toUpperCase() }}",
    "{{ text.toLocaleLowerCase() }}",
    "{{ text.toLocaleUpperCase() }}",
    r#"<div [title]="name.toLowerCase()">Content</div>"#,
    r#"<div title="{{ name.toUpperCase() }}">Content</div>"#,
];

#[test]
fn reports_default() {
    insta::assert_snapshot!(invalid(&only("prefer-built-in-pipes", ""), INVALID_DEFAULT));
}

const VALID_DISALLOW_LIST: &[&str] = &["{{ name.toLowerCase() }}"];

#[test]
fn accepts_disallow_list() {
    assert_valid(
        &only("prefer-built-in-pipes", r#", {"disallowList": ["toUpperCase"]}"#),
        VALID_DISALLOW_LIST,
    );
}

const VALID_ALLOW_IN_OUTPUT_HANDLERS_FALSE: &[&str] =
    &[r#"<button (click)="handleClick()">Click</button>"#];

#[test]
fn accepts_allow_in_output_handlers_false() {
    assert_valid(
        &only("prefer-built-in-pipes", r#", {"allowInOutputHandlers": false}"#),
        VALID_ALLOW_IN_OUTPUT_HANDLERS_FALSE,
    );
}

const INVALID_ALLOW_IN_OUTPUT_HANDLERS_FALSE: &[&str] =
    &[r#"<button (click)="handleClick(name.toLowerCase())">Click</button>"#];

#[test]
fn reports_allow_in_output_handlers_false() {
    insta::assert_snapshot!(invalid(
        &only("prefer-built-in-pipes", r#", {"allowInOutputHandlers": false}"#),
        INVALID_ALLOW_IN_OUTPUT_HANDLERS_FALSE
    ));
}

const INVALID_DISALLOW_LIST_2: &[&str] = &["{{ name.toUpperCase() }}"];

#[test]
fn reports_disallow_list_2() {
    insta::assert_snapshot!(invalid(
        &only("prefer-built-in-pipes", r#", {"disallowList": ["toUpperCase", "toLowerCase"]}"#),
        INVALID_DISALLOW_LIST_2
    ));
}

const INVALID_DISALLOW_LIST_3: &[&str] = &["{{ date.getFullYear() }}"];

#[test]
fn reports_disallow_list_3() {
    insta::assert_snapshot!(invalid(
        &only("prefer-built-in-pipes", r#", {"disallowList": ["getFullYear"]}"#),
        INVALID_DISALLOW_LIST_3
    ));
}
