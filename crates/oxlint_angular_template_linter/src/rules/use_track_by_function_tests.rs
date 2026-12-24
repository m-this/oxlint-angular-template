//! The cases of angular-eslint 22.9.0.

use super::super::tests::{assert_valid, invalid, only};

const VALID_DEFAULT: &[&str] = &[
    r#"<div *ngFor="let item of [1, 2, 3]; trackBy: trackByFn">
  {{ item }}
</div>"#,
    r#"<div *ngFor="let item of [1, 2, 3]; let i = index; trackBy: trackByFn">
  {{ item }}
</div>"#,
    r#"<div *ngFor="let item of [1, 2, 3]; trackBy : trackByFn">
  {{ item }}
</div>"#,
    r"<div *ngFor='let item of [1, 2, 3]; let i = index; trackBy: trackByFn'>
  {{ item }}
</div>",
    r#"<div *ngFor  =  "let item of [1, 2, 3]; let i = index; trackBy : trackByFn">
  {{ item }}
</div>"#,
    r#"<ng-template ngFor let-item [ngForOf]="[1, 2, 3]" let-i="index"
  [ngForTrackBy]="trackByFn">
  {{ item }}
</ng-template>"#,
    r#"<div *ngFor="let item of ['a', 'b', 'c']; index as i; trackBy: trackByFn">
  {{ item }}
</div>
<ng-template ngFor let-item [ngForOf]="[1, 2, 3]" let-i="index"
  [ngForTrackBy]="trackByFn">
  {{ item }}
</ng-template>"#,
    r#"<div *ngFor="
  let item of [1, 2, 3];
  let i = index;
  trackBy : trackByFn
">"#,
];

#[test]
fn accepts_default() {
    assert_valid(&only("use-track-by-function", ""), VALID_DEFAULT);
}

const INVALID_DEFAULT: &[&str] = &[
    r#"<ul>
  <li *ngFor="let item of [1, 2, 3];">
    {{ item }}
  </li>
</ul>"#,
    r#"<ng-template ngFor let-item [ngForOf]="[1, 2, 3]" let-i="index">
  {{ item }}
</ng-template>"#,
    r#"<div *ngFor="let item of [1, 2, 3]; trackBy: trackByFn">
  {{ item }}
</div>
<ul>
  <li *ngFor="let item of [1, 2, 3];">
    {{ item }}
  </li>
</ul>"#,
    r#"<div *ngFor="let item of [1, 2, 3];">
  {{ item }}
</div>
<ng-template ngFor let-item [ngForOf]="[1, 2, 3]" let-i="index">
  {{ item }}
</ng-template>"#,
];

#[test]
fn reports_default() {
    insta::assert_snapshot!(invalid(&only("use-track-by-function", ""), INVALID_DEFAULT));
}

const VALID_ALIAS: &[&str] = &[
    r#"<div *ngFor="
  let item of [1, 2, 3];
  let i = index;
  trackByProperty: 'id'
">"#,
    r#"<ng-template ngFor let-item [ngForOf]="[1, 2, 3]" let-i="index" [ngForTrackByProperty]="trackByFn">
  {{ item }}
</ng-template>"#,
];

#[test]
fn accepts_alias() {
    assert_valid(
        &only("use-track-by-function", r#", {"alias": ["ngForTrackByProperty"]}"#),
        VALID_ALIAS,
    );
}

const INVALID_ALIAS: &[&str] = &[
    r#"<ul>
  <li *ngFor="let item of [1, 2, 3];">
    {{ item }}
  </li>
</ul>"#,
    r#"<ng-template ngFor let-item [ngForOf]="[1, 2, 3]" let-i="index">
  {{ item }}
</ng-template>"#,
    r#"<div *ngFor="let item of [1, 2, 3]; trackBy: trackByFn">
  {{ item }}
</div>
<div *ngFor="let item of [1, 2, 3]; trackByProperty: trackByFn">
  {{ item }}
</div>
<ul>
  <li *ngFor="let item of [1, 2, 3];">
    {{ item }}
  </li>
</ul>"#,
];

#[test]
fn reports_alias() {
    insta::assert_snapshot!(invalid(
        &only("use-track-by-function", r#", {"alias": ["ngForTrackByProperty"]}"#),
        INVALID_ALIAS
    ));
}

const VALID_ALIAS_2: &[&str] = &[r#"<div *ngFor="let photo of photos; trackById"></div>"#];

#[test]
fn accepts_alias_2() {
    assert_valid(
        &only("use-track-by-function", r#", {"alias": ["ngForTrackById"]}"#),
        VALID_ALIAS_2,
    );
}
