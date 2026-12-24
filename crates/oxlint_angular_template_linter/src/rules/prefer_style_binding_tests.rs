//! The cases of angular-eslint 22.9.0.

use super::super::tests::{assert_valid, invalid, only};

const VALID_DEFAULT: &[&str] = &[
    r#"<div [style.color]="textColor"></div>"#,
    r#"<div style="color: red"></div>"#,
    r#"<div style="margin: 0" [style.color]="textColor"></div>"#,
    r#"<div [style.color]="textColor" [style.background-color]="backgroundColor"></div>"#,
    r#"<section [style.height.px]="sectionHeightInPixels()"></section>"#,
    r#"<div [style]="{ color: textColor, 'background-color': backgroundColor }"></div>"#,
    r#"<div [style]="'display: flex; padding: 8px'"></div>"#,
    r#"<div [style]="styles"></div>"#,
    r#"<div [style]="getStyles()"></div>"#,
    r#"<button [style.display]="isExpanded() ? 'block' : 'none'">Toggle</button>"#,
    r#"<input type="text" [style.width.px]="inputWidth" [value]="inputValue">"#,
    r#"<div [ngClass]="{ active: isActive }"></div>"#,
    r#"<div [class.active]="isActive"></div>"#,
    r#"<div [myNgStyle]="styles"></div>"#,
    r#"<div [style.width]="'30px'"></div>"#,
    r#"<div [style.width]="`${width}px`"></div>"#,
];

#[test]
fn accepts_default() {
    assert_valid(&only("prefer-style-binding", ""), VALID_DEFAULT);
}

const INVALID_DEFAULT: &[&str] = &[
    r#"<div [ngStyle]="{ color: textColor, 'background-color': backgroundColor }"></div>"#,
    r#"<div [ngStyle]="styles"></div>"#,
    r#"<div [ngStyle]="getStyles()"></div>"#,
    r#"<button [ngStyle]="isActive ? activeStyles : inactiveStyles"></button>"#,
    r#"<div style="margin: 0" [ngStyle]="dynamicStyles"></div>"#,
    r#"<div [ngStyle]="{ color: textColor }" [style.font-weight]="'bold'"></div>"#,
    r#"<input type="text" [ngStyle]="inputStyles" [value]="text">"#,
    r#"<app-card [ngStyle]="cardStyles"></app-card>"#,
    r#"<div [ngStyle]="{ 'max-width.px': width }"></div>"#,
    r#"<div bind-ngStyle="styles"></div>"#,
    r#"<div *ngIf="visible" [ngStyle]="styles"></div>"#,
    r#"<li *ngFor="let item of items" [ngStyle]="item.styles"></li>"#,
];

#[test]
fn reports_default() {
    insta::assert_snapshot!(invalid(&only("prefer-style-binding", ""), INVALID_DEFAULT));
}

const VALID_BIND_UNITS_TRUE: &[&str] = &[
    r#"<section [style.height.px]="sectionHeightInPixels()"></section>"#,
    r#"<div [style.width]="'auto'"></div>"#,
    r#"<div [style.width]="'30foo'"></div>"#,
    r#"<div [style.margin]="'0 10px'"></div>"#,
    r#"<div [style.padding]="`${top}px ${left}px`"></div>"#,
    r#"<div [style.width]="`calc(${width}px)`"></div>"#,
    r#"<div [style.width]="width + 'px'"></div>"#,
    r#"<div [style]="'width: 30px'"></div>"#,
    r#"<div [class.w-30px]="'30px'"></div>"#,
    r#"<div [title]="'30px'"></div>"#,
    r#"<div *ngIf="visible" [style.width.px]="width"></div>"#,
    r#"<div style.width="30px"></div>"#,
    r#"<div style.padding="{{top}}px {{left}}px"></div>"#,
    r#"<div style.width="calc({{width}}px)"></div>"#,
];

#[test]
fn accepts_bind_units_true() {
    assert_valid(&only("prefer-style-binding", r#", {"bindUnits": true}"#), VALID_BIND_UNITS_TRUE);
}

const INVALID_BIND_UNITS_TRUE: &[&str] = &[
    r#"<div [style.width]="'30px'"></div>"#,
    r#"<div [style.margin-top]="'-12.5%'"></div>"#,
    r#"<div [style.height]="`${height()}em`"></div>"#,
    r#"<div bind-style.width="'30px'"></div>"#,
    r#"<div [style.width]="`${sizes['md']}px`"></div>"#,
    r#"<div [ngStyle]="styles" [style.width]="'30px'"></div>"#,
    r#"<div *ngIf="visible" [style.width]="'30px'"></div>"#,
    r#"<li *ngFor="let item of items" [style.width]="'30px'"></li>"#,
    r#"<div [style.--gap]="'8px'"></div>"#,
    r#"<div [style.width]="('30px')"></div>"#,
    r#"<div [style.width]="`${sizes[&quot;md&quot;]}px`"></div>"#,
    r#"<div [style.width]="  '30px'  "></div>"#,
    r#"<div [style.width]="  `${width}px`  "></div>"#,
    r#"<div style.width="{{width}}px"></div>"#,
    r#"<div style.height="{{ height() }}em"></div>"#,
    r#"<div [style.width]="'30PX'"></div>"#,
    r#"<div [style.width]="`${width}PX`"></div>"#,
    r#"<div [style.width]="'.5em'"></div>"#,
    r#"<div [style.width]="'+30px'"></div>"#,
    r#"<div [style.--task-gap]="`${gap()}px`"></div>"#,
    r#"<div [style.width]="`${16}px`"></div>"#,
    r#"<div [style.width]="`${'16'}px`"></div>"#,
    r#"<div style.width="{{16}}px"></div>"#,
    r#"<div [style.width]="`${null}px`"></div>"#,
    r#"<div [style.font-size]="'1.5rem'"></div>"#,
    r#"<div [style.height]="'100vh'"></div>"#,
    r#"<div [style.width]="'50vw'"></div>"#,
    r#"<div [style.height]="'100dvh'"></div>"#,
    r#"<div [style.transition-duration]="'200ms'"></div>"#,
    r#"<div [style.animation-duration]="'2s'"></div>"#,
    r#"<div [style.rotate]="'45deg'"></div>"#,
    r#"<div [style.grid-auto-rows]="'1fr'"></div>"#,
    r#"<div [style.font-size]="`${size()}rem`"></div>"#,
    r#"<div [style.min-height]="`${height()}vh`"></div>"#,
    r#"<div [style.transition-duration]="`${duration()}ms`"></div>"#,
    r#"<div [style.animation-delay]="`${delay}s`"></div>"#,
    r#"<div [style.rotate]="`${angle()}deg`"></div>"#,
];

#[test]
fn reports_bind_units_true() {
    insta::assert_snapshot!(invalid(
        &only("prefer-style-binding", r#", {"bindUnits": true}"#),
        INVALID_BIND_UNITS_TRUE
    ));
}
