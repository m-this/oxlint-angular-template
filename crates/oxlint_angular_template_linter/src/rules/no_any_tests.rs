//! The cases of angular-eslint 22.9.0.

use super::super::tests::{assert_valid, invalid, only};

const VALID_DEFAULT: &[&str] = &[
    "{{ $any }}",
    "{{ obj.$any() }}",
    "{{ obj?.x?.y!.z!.$any() }}",
    "{{ obj[read][$any] }}",
    "{{ $any['test'] }}",
    "{{ obj['test'].$any }}",
    "{{ obj['test'].$any() }}",
    "{{ obj.$any()['test'] }}",
    "{{ test()['value'] }}",
    r#"<a [href]="$test()">Click here</a>"#,
    r#"<button type="button" (click)="anyClick()">Click here</button>"#,
    r#"{{ $any }}
{{ obj?.x?.y!.z!.$any() }}
<a [href]="$test()">Click here</a>
<button type="button" (click)="anyClick()">Click here</button>"#,
];

#[test]
fn accepts_default() {
    assert_valid(&only("no-any", ""), VALID_DEFAULT);
}

const INVALID_DEFAULT: &[&str] = &[
    "{{ $any(framework).name }}",
    "{{ this.$any(framework).name }}",
    r#"<a [href]="$any(getHref())">Click here</a>"#,
    r#"<div *ngIf="$any(attributeList)['NPSScore']">Content</div>"#,
    "<div>{{ $any(attributeList)['NPSScore'] }}</div>",
    "<div>{{ this.$any(attributeList)['NPSScore'] }}</div>",
    "<div>{{ $any(attributeList)['NPSScore']['another'] }}</div>",
    r#"{{ $any(framework).name }}
<div>
  {{ this.$any(framework).name }}
</div>
<a [href]="$any(getHref())">Click here</a>'"#,
    r#"<ng-template (activate)="value = $any(event)"></ng-template>"#,
    r#"<ng-template *ngIf="show" (activate)="value = $any(event)"></ng-template>"#,
    r#"<button *ngIf="show" (click)="value = $any(event)"></button>"#,
];

#[test]
fn reports_default() {
    insta::assert_snapshot!(invalid(&only("no-any", ""), INVALID_DEFAULT));
}
