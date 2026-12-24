//! The cases of angular-eslint 22.9.0.

use super::super::tests::{assert_valid, invalid, only};

const VALID_DEFAULT: &[&str] = &[
    r#"<img alt="nothing">"#,
    r#"<img ngSrc="http://localhost">"#,
    r#"<img [ngSrc]="'http://localhost'">"#,
    r#"<img [ngSrc]="value">"#,
    r#"<IMG [ngSrc]="value">"#,
    r#"<img src="data:image/jpeg;base64">"#,
    r#"<img [src]="'data:image/jpeg;base64'">"#,
    r#"<img [src]="'data:' + value">"#,
    r#"<img [attr.src]="'data:image/jpeg;base64'">"#,
    r#"<img [attr.src]="'data:' + value">"#,
];

#[test]
fn accepts_default() {
    assert_valid(&only("prefer-ngsrc", ""), VALID_DEFAULT);
}

const INVALID_DEFAULT: &[&str] = &[
    r#"<img src="http://localhost">"#,
    r#"<img src="http://src.com">"#,
    r#"<img [src]="'http://localhost'">"#,
    r#"<img [src]="value">"#,
    r#"<img [attr.src]="value">"#,
    r#"<img [attr.src]="'http://localhost'">"#,
    r#"<img [src]="'http://' + value">"#,
    r#"<IMG [src]="value">"#,
    r#"<img ngSrc="http://localhost" src="http://localhost">"#,
    r#"<img ngSrc="http://src.com" src="http://src.com">"#,
    r#"<img ngSrc="http://localhost" [src]="'http://localhost'">"#,
    r#"<img ngSrc="http://localhost" [src]="value">"#,
    r#"<img [ngSrc]="otherValue" src="http://localhost">"#,
    r#"<img [ngSrc]="otherValue" [src]="'http://localhost'">"#,
    r#"<img [ngSrc]="otherValue" [src]="value">"#,
    r#"<img [src]="otherValue" [ngSrc]="value">"#,
    r#"<img src="data:image/png;base64" [ngSrc]="otherValue">"#,
    r#"<img [attr.src]="'data:image/png;base64'" [ngSrc]="otherValue">"#,
    r#"<img [src]="'data:image/png;base64'" [ngSrc]="otherValue">"#,
    r#"<img [src]="'data:' + value" [ngSrc]="otherValue">"#,
    r#"<img
  src="http://localhost">"#,
    r#"<img
  [src]="value"
  alt="test">"#,
    r#"<img
  [attr.src]="value"
  width="100">"#,
    r#"<img
  ngSrc="http://localhost"
  src="http://localhost">"#,
    r#"<img
  [ngSrc]="otherValue"
  [src]="value"
  alt="test">"#,
    r#"<img alt="test"
  [src]="value"
>"#,
];

#[test]
fn reports_default() {
    insta::assert_snapshot!(invalid(&only("prefer-ngsrc", ""), INVALID_DEFAULT));
}
