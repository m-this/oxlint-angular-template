//! The cases of angular-eslint 22.9.0.

use super::super::tests::{assert_valid, invalid, only};

const VALID_DEFAULT: &[&str] = &[
    r#"<img alt="Foo eating a sandwich.">"#,
    r#"<img src="foo" [attr.alt]="altText">"#,
    r#"<img src="foo" [attr.alt]="'Alt Text'">"#,
    r#"<img src="foo" alt="">"#,
    r#"<object aria-label="foo">"#,
    r#"<object aria-labelledby="id1">"#,
    "<object>Meaningful description</object>",
    r#"<object title="An object">"#,
    r#"<area aria-label="foo" />"#,
    r#"<area aria-labelledby="id1" />"#,
    r#"<area alt="This is descriptive!" />"#,
    r#"<input type="text">"#,
    r#"<input type="image" alt="This is descriptive!">"#,
    r#"<input type="image" aria-label="foo">"#,
    r#"<input type="image" aria-labelledby="id1">"#,
    r#"<div [attr.stylesheet]="x">"#,
];

#[test]
fn accepts_default() {
    assert_valid(&only("no-inline-styles", ""), VALID_DEFAULT);
}

const INVALID_DEFAULT: &[&str] = &[
    r#"<ng-template>
  <div>
    <img style="position: relative;">
  </div>
</ng-template>"#,
    r#"<object style="padding: 30px;"></object>"#,
    r#"<area style="padding: 30px;" />"#,
    r#"<input style="color: red;">"#,
    r#"<input [attr.style]="'padding: 10px;'">"#,
    r#"<input [style.background-color]="'#fff'">"#,
    r#"<input [ngStyle]="'background-color: #fff'">"#,
    r#"<input *ngIf="show" [attr.style]="'padding: 10px;'">"#,
];

#[test]
fn reports_default() {
    insta::assert_snapshot!(invalid(&only("no-inline-styles", ""), INVALID_DEFAULT));
}

const VALID_ALLOW_NG_STYLE_TRUE: &[&str] =
    &[r#"<input [ngStyle]="{ 'background-color': '#fff' }">"#];

#[test]
fn accepts_allow_ng_style_true() {
    assert_valid(
        &only("no-inline-styles", r#", {"allowNgStyle": true}"#),
        VALID_ALLOW_NG_STYLE_TRUE,
    );
}

const INVALID_ALLOW_NG_STYLE_TRUE: &[&str] = &[
    r#"<input [style]="'border: 1px solid black;'" [ngStyle]="{ 'padding': '10px' }" [style.background-color]="'#fff'">"#,
];

#[test]
fn reports_allow_ng_style_true() {
    insta::assert_snapshot!(invalid(
        &only("no-inline-styles", r#", {"allowNgStyle": true}"#),
        INVALID_ALLOW_NG_STYLE_TRUE
    ));
}

const VALID_ALLOW_BIND_TO_STYLE_TRUE: &[&str] = &[
    r#"<input [style.backgroundColor]="'#fff'">"#,
    r#"<input [style]="{ 'background-color': '#fff' }">"#,
    r#"<input [style]="styleObject">"#,
    r#"<input [style.width.px]="w">"#,
    r#"<input style="{{ x }}">"#,
    r#"<input bind-style="x">"#,
];

#[test]
fn accepts_allow_bind_to_style_true() {
    assert_valid(
        &only("no-inline-styles", r#", {"allowBindToStyle": true}"#),
        VALID_ALLOW_BIND_TO_STYLE_TRUE,
    );
}

const INVALID_ALLOW_BIND_TO_STYLE_TRUE: &[&str] = &[r#"<input [attr.style]="'padding: 10px;'">"#];

#[test]
fn reports_allow_bind_to_style_true() {
    insta::assert_snapshot!(invalid(
        &only("no-inline-styles", r#", {"allowBindToStyle": true}"#),
        INVALID_ALLOW_BIND_TO_STYLE_TRUE
    ));
}

const VALID_ALLOW_NG_STYLE_TRUE_ALLOW_BIND_TO_STYLE_TRUE: &[&str] = &[
    r#"<input [ngStyle]="{ 'background-color': 'red' }" [style.background-color]="'#fff'">"#,
    r#"<input [ngStyle]="{ 'background-color': 'red' }" [style]="styleObject" [style.background-color]="'#fff'">"#,
];

#[test]
fn accepts_allow_ng_style_true_allow_bind_to_style_true() {
    assert_valid(
        &only("no-inline-styles", r#", {"allowNgStyle": true, "allowBindToStyle": true}"#),
        VALID_ALLOW_NG_STYLE_TRUE_ALLOW_BIND_TO_STYLE_TRUE,
    );
}

const VALID_ALLOW_BIND_TO_STYLE_DYNAMIC: &[&str] = &[
    r#"<div [style.color]="textColor"></div>"#,
    r#"<div [style.width.px]="column.width"></div>"#,
    r#"<div [style]="styleObject"></div>"#,
    r#"<div [style]="{ color: textColor, 'background-color': backgroundColor }"></div>"#,
    r#"<div [style]="{ color: 'red', 'background-color': backgroundColor }"></div>"#,
    r#"<div [style.width.px]="getWidth()"></div>"#,
    r#"<div [style.color]="color$ | async"></div>"#,
    r#"<div [style.color]="isActive ? 'green' : 'gray'"></div>"#,
    r#"<div [style.width]="width + 'px'"></div>"#,
    r#"<div [style.width]="`${width}px`"></div>"#,
    r#"<div [style.opacity]="-offset"></div>"#,
    r#"<div [style.top.px]="positions[index]"></div>"#,
    r#"<div [style.color]="config?.color"></div>"#,
    r#"<div style="color: {{ textColor }}"></div>"#,
    r#"<div bind-style="styleObject"></div>"#,
    r#"<div [style]="{ ...baseStyles }"></div>"#,
];

#[test]
fn accepts_allow_bind_to_style_dynamic() {
    assert_valid(
        &only("no-inline-styles", r#", {"allowBindToStyle": "dynamic"}"#),
        VALID_ALLOW_BIND_TO_STYLE_DYNAMIC,
    );
}

const INVALID_ALLOW_BIND_TO_STYLE_DYNAMIC: &[&str] = &[
    r#"<div [style.color]="'red'"></div>"#,
    r#"<div [style.width.px]="100"></div>"#,
    r#"<div [style]="'color: red'"></div>"#,
    r#"<div [style]="{ color: 'red', 'background-color': '#fff' }"></div>"#,
    r#"<div [style.width]="10 + 'px'"></div>"#,
    r#"<div [style.color]="true ? 'red' : 'blue'"></div>"#,
    r#"<div [style.width]="`100px`"></div>"#,
    r#"<div style="color: {{ 'red' }}"></div>"#,
    r#"<div [attr.style]="styles"></div>"#,
];

#[test]
fn reports_allow_bind_to_style_dynamic() {
    insta::assert_snapshot!(invalid(
        &only("no-inline-styles", r#", {"allowBindToStyle": "dynamic"}"#),
        INVALID_ALLOW_BIND_TO_STYLE_DYNAMIC
    ));
}

const VALID_ALLOW_NG_STYLE_DYNAMIC: &[&str] =
    &[r#"<div [ngStyle]="{ color: textColor }"></div>"#, r#"<div [ngStyle]="styleObject"></div>"#];

#[test]
fn accepts_allow_ng_style_dynamic() {
    assert_valid(
        &only("no-inline-styles", r#", {"allowNgStyle": "dynamic"}"#),
        VALID_ALLOW_NG_STYLE_DYNAMIC,
    );
}

const INVALID_ALLOW_NG_STYLE_DYNAMIC: &[&str] =
    &[r#"<div [ngStyle]="{ color: 'red' }"></div>"#, r#"<div [ngStyle]="'color: red'"></div>"#];

#[test]
fn reports_allow_ng_style_dynamic() {
    insta::assert_snapshot!(invalid(
        &only("no-inline-styles", r#", {"allowNgStyle": "dynamic"}"#),
        INVALID_ALLOW_NG_STYLE_DYNAMIC
    ));
}

const VALID_ALLOW_NG_STYLE_DYNAMIC_ALLOW_BIND_TO_STYLE_DYNAMIC: &[&str] =
    &[r#"<div [ngStyle]="{ 'font-size.px': fontSize }" [style.color]="textColor"></div>"#];

#[test]
fn accepts_allow_ng_style_dynamic_allow_bind_to_style_dynamic() {
    assert_valid(
        &only(
            "no-inline-styles",
            r#", {"allowNgStyle": "dynamic", "allowBindToStyle": "dynamic"}"#,
        ),
        VALID_ALLOW_NG_STYLE_DYNAMIC_ALLOW_BIND_TO_STYLE_DYNAMIC,
    );
}

const INVALID_ALLOW_NG_STYLE_DYNAMIC_ALLOW_BIND_TO_STYLE_DYNAMIC: &[&str] =
    &[r#"<div [ngStyle]="{ color: 'red' }" [style.width.px]="column.width"></div>"#];

#[test]
fn reports_allow_ng_style_dynamic_allow_bind_to_style_dynamic() {
    insta::assert_snapshot!(invalid(
        &only(
            "no-inline-styles",
            r#", {"allowNgStyle": "dynamic", "allowBindToStyle": "dynamic"}"#
        ),
        INVALID_ALLOW_NG_STYLE_DYNAMIC_ALLOW_BIND_TO_STYLE_DYNAMIC
    ));
}

const VALID_ALLOW_NG_STYLE_DYNAMIC_ALLOW_BIND_TO_STYLE_TRUE: &[&str] =
    &[r#"<div [ngStyle]="{ color: textColor }" [style.color]="'red'"></div>"#];

#[test]
fn accepts_allow_ng_style_dynamic_allow_bind_to_style_true() {
    assert_valid(
        &only("no-inline-styles", r#", {"allowNgStyle": "dynamic", "allowBindToStyle": true}"#),
        VALID_ALLOW_NG_STYLE_DYNAMIC_ALLOW_BIND_TO_STYLE_TRUE,
    );
}

const INVALID_ALLOW_NG_STYLE_TRUE_ALLOW_BIND_TO_STYLE_FALSE: &[&str] = &[
    r#"<input [style]="'border: 1px solid black;'">"#,
    r#"<input [ngStyle]="{ 'padding': '10px' }" [style]="'border: 1px solid black;'">"#,
];

#[test]
fn reports_allow_ng_style_true_allow_bind_to_style_false() {
    insta::assert_snapshot!(invalid(
        &only("no-inline-styles", r#", {"allowNgStyle": true, "allowBindToStyle": false}"#),
        INVALID_ALLOW_NG_STYLE_TRUE_ALLOW_BIND_TO_STYLE_FALSE
    ));
}

const INVALID_ALLOW_NG_STYLE_TRUE_ALLOW_BIND_TO_STYLE_DYNAMIC: &[&str] =
    &[r#"<div [ngStyle]="{ color: 'red' }" [style.color]="'blue'"></div>"#];

#[test]
fn reports_allow_ng_style_true_allow_bind_to_style_dynamic() {
    insta::assert_snapshot!(invalid(
        &only("no-inline-styles", r#", {"allowNgStyle": true, "allowBindToStyle": "dynamic"}"#),
        INVALID_ALLOW_NG_STYLE_TRUE_ALLOW_BIND_TO_STYLE_DYNAMIC
    ));
}
