//! The cases of angular-eslint 22.9.0.

use super::super::tests::{assert_valid, invalid, only};

const VALID_DEFAULT: &[&str] = &[
    "{{ info }}",
    r#"<button type="button" (click)="handleClick()">Click Here</button>"#,
    r#"<ng-template (activate)="onActivate()"></ng-template>"#,
    "{{ $any(info) }}",
    r#"<input (change)="obj?.changeHandler()">"#,
    r#"<form [formGroup]="form" (ngSubmit)="form.valid || save()"></form>"#,
    r#"<form [formGroup]="form" (ngSubmit)="form.valid && save()"></form>"#,
    r#"<form [formGroup]="form" (ngSubmit)="id ? save() : edit()"></form>"#,
    r"@if (condition) {
  <div></div>
} @else if (otherCondition) {
  <div></div>
} @else {
  <div></div>
}",
    r"@switch (condition) {
  @case(value) {
    <div></div>
  }
  @default {
    <div></div>
  }
}",
    r"@for (item of list; track item.id) {
  <div></div>
} @empty {
  <div></div>
}",
    r"@defer (on viewport(ref); prefetch on viewport(ref)) {
  <div></div>
} @error {
  <div></div>
} @loading {
  <div></div>
} @placeholder {
  <div></div>
}",
];

#[test]
fn accepts_default() {
    assert_valid(&only("no-call-expression", ""), VALID_DEFAULT);
}

const INVALID_DEFAULT: &[&str] = &[
    "<div>{{ getInfo() }}</div>",
    r#"<a href="{{ getUrls().user }}"></a>"#,
    r#"<p [test]="test?.getInfo()"></p>"#,
    r#"<a [href]="id && createUrl() && test($any)">info</a>
{{ id || obj?.nested1() }}"#,
    r#"<a [href]="id ? a?.createUrl() : editUrl(3)">info</a>
{{ 1 === 2 ? 3 : obj?.nested1() }}"#,
    r#"{{ obj?.nested1() }} {{ obj!.nested1() }}
<button [type]="obj!.$any(b)!.getType()">info</button>
<a [href]="obj.propertyA?.href()">info</a>"#,
    r#"@if (foo()) {
  <div [id]="foo()"></div>
} @else if (foo()) {
  <div [id]="foo()"></div>
} @else {
  <div [id]="foo()"></div>
}"#,
    r#"@switch (foo()) {
  @case(foo()) {
    <div [id]="foo()"></div>
  }
  @default {
    <div [id]="foo()"></div>
  }
}"#,
    r#"@for (item of getFooList(); track item.getId()) {
  <div [id]="foo()"></div>
} @empty {
  <div [id]="foo()"></div>
}"#,
    r#"@defer (when foo(); prefetch when foo()) {
  <div [id]="foo()"></div>
} @error {
  <div [id]="foo()"></div>
} @loading {
  <div [id]="foo()"></div>
} @placeholder {
  <div [id]="foo()"></div>
}"#,
    r"@defer (on idle; hydrate when foo()) {
  <div></div>
}",
    r"@boundary {
  <div></div>
} @error (when isNetworkError($error)) {
  <div></div>
}",
    r"@boundary {
  {{ load() }}
} @error (let err = $error; when isNetworkError(err)) {
  {{ retry() }}
} @error {
  {{ report($error) }}
}",
    r"{{ typeof getValue() }}
@if (typeof getType() === 'string') {
  <div></div>
}",
    r#"<div [title]="void getTitle()"></div>"#,
    "{{ -getOffset() }} {{ +getCount() }}",
    "{{ foo(bar(), baz()) }}",
    "{{ foo()() }}",
    "{{ foo().bar() }}",
    r#"<a *ngIf="show" [href]="getHref()">info</a>"#,
    r#"<ng-template *ngIf="show" [ngTemplateOutlet]="getTemplate()"></ng-template>"#,
    r#"<ng-template [ngIf]="show" [ngIfElse]="getTemplate()"></ng-template>"#,
];

#[test]
fn reports_default() {
    insta::assert_snapshot!(invalid(&only("no-call-expression", ""), INVALID_DEFAULT));
}

const VALID_ALLOW_LIST_ALLOW_PREFIX_ALLOW_SUFFIX: &[&str] =
    &[r#"{{ obj?.nested() }} {{ obj!.nested() }}
<a [href]="getHref()">info</a>
{{ $validWithPrefix() }} {{ validWithSuffix$() }}"#];

#[test]
fn accepts_allow_list_allow_prefix_allow_suffix() {
    assert_valid(
        &only(
            "no-call-expression",
            r#", {"allowList": ["nested", "getHref"], "allowPrefix": "$", "allowSuffix": "$"}"#,
        ),
        VALID_ALLOW_LIST_ALLOW_PREFIX_ALLOW_SUFFIX,
    );
}

const INVALID_ALLOW_LIST: &[&str] = &["{{ notOk().ok() }}"];

#[test]
fn reports_allow_list() {
    insta::assert_snapshot!(invalid(
        &only("no-call-expression", r#", {"allowList": ["ok"]}"#),
        INVALID_ALLOW_LIST
    ));
}
