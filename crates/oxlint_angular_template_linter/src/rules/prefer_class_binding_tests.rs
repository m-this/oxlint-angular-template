//! The cases of angular-eslint 22.9.0.

use super::super::tests::{assert_valid, invalid, only};

const VALID_DEFAULT: &[&str] = &[
    r#"<div [class.active]="isActive"></div>"#,
    r#"<div class="static-class"></div>"#,
    r#"<div class="static" [class.active]="isActive"></div>"#,
    r#"<div [class.active]="isActive" [class.disabled]="isDisabled"></div>"#,
    r#"<button [class.active]="isActive && !isDisabled">Click</button>"#,
    r#"<input type="text" [class.error]="hasError" [value]="inputValue">"#,
    r#"<div [ngClass]="{'btn btn-primary': isPrimary}"></div>"#,
    r#"<div [ngClass]="{'alert alert-danger': hasError, 'alert-success': !hasError}"></div>"#,
    r#"<button [ngClass]="{'btn btn-lg btn-block': isLarge}">Submit</button>"#,
    r#"<div [ngClass]="{'btn btn-primary': isPrimary, 'active': isActive}"></div>"#,
];

#[test]
fn accepts_default() {
    assert_valid(&only("prefer-class-binding", ""), VALID_DEFAULT);
}

const INVALID_DEFAULT: &[&str] = &[
    r#"<div [ngClass]="className"></div>"#,
    r#"<div [ngClass]="getClasses()"></div>"#,
    r#"<button [ngClass]="isActive ? 'active' : 'inactive'"></button>"#,
    r#"<div class="static" [ngClass]="dynamicClass"></div>"#,
    r#"<input type="text" [ngClass]="inputClass" [value]="text">"#,
    r#"<div [ngClass]="['class1', 'class2']"></div>"#,
    r#"<div [ngClass]="{ active: true, disabled: false }"></div>"#,
];

#[test]
fn reports_default() {
    insta::assert_snapshot!(invalid(&only("prefer-class-binding", ""), INVALID_DEFAULT));
}
