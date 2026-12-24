//! The cases of angular-eslint 22.9.0.

use super::super::tests::{assert_valid, invalid, only};

const VALID_MAX_COMPLEXITY_1: &[&str] = &[
    r#"<div *ngIf="a === '1'">
  <div>{{ person.name }}</div>
</div>"#,
    r"@if (condition) {
  <div>Content</div>
} @else {
  <div>Other</div>
}",
    r"@for (item of items; track item.id) {
  {{ item }}
}",
];

#[test]
fn accepts_max_complexity_1() {
    assert_valid(
        &only("cyclomatic-complexity", r#", {"maxComplexity": 1}"#),
        VALID_MAX_COMPLEXITY_1,
    );
}

const VALID_MAX_COMPLEXITY_2: &[&str] = &[r#"<div *ngIf="a === '1'">
  <div *ngFor="let person of persons; trackBy: trackByFn">
    {{ person.name }}
  </div>
</div>"#];

#[test]
fn accepts_max_complexity_2() {
    assert_valid(
        &only("cyclomatic-complexity", r#", {"maxComplexity": 2}"#),
        VALID_MAX_COMPLEXITY_2,
    );
}

const VALID_MAX_COMPLEXITY_5: &[&str] = &[r#"<div *ngIf="a === '1'">
  <div *ngFor="let person of persons; trackBy: trackByFn">
    {{ person.name }}
    <div [ngSwitch]="person.emotion">
      <app-happy-hero    *ngSwitchCase="'happy'" [hero]="currentHero"></app-happy-hero>
      <app-sad-hero      *ngSwitchCase="'sad'"   [hero]="currentHero"></app-sad-hero>
      <app-unknown-hero  *ngSwitchDefault        [hero]="currentHero"></app-unknown-hero>
    </div>
  </div>
</div>"#];

#[test]
fn accepts_max_complexity_5() {
    assert_valid(
        &only("cyclomatic-complexity", r#", {"maxComplexity": 5}"#),
        VALID_MAX_COMPLEXITY_5,
    );
}

const INVALID_MAX_COMPLEXITY_5: &[&str] = &[r#"<div *ngIf="a === '1'">
  <div *ngFor="let person of persons; trackBy: trackByFn">
    <div *ngIf="a === '1'">{{ person.name }}</div>
    <div [ngSwitch]="person.emotion">
      <app-happy-hero    *ngSwitchCase="'happy'"    [hero]="currentHero"></app-happy-hero>
      <app-sad-hero      *ngSwitchCase="'sad'"      [hero]="currentHero"></app-sad-hero>
      <app-confused-hero *ngSwitchCase="'confused'" [hero]="currentHero"></app-confused-hero>
      <app-unknown-hero  *ngSwitchDefault           [hero]="currentHero"></app-unknown-hero>
    </div>
  </div>
</div>"#];

#[test]
fn reports_max_complexity_5() {
    insta::assert_snapshot!(invalid(
        &only("cyclomatic-complexity", r#", {"maxComplexity": 5}"#),
        INVALID_MAX_COMPLEXITY_5
    ));
}

const VALID_MAX_COMPLEXITY_3: &[&str] = &[r"@switch (value) {
  @case ('a') { <span>A</span> }
  @case ('b') { <span>B</span> }
  @default { <span>Default</span> }
}"];

#[test]
fn accepts_max_complexity_3() {
    assert_valid(
        &only("cyclomatic-complexity", r#", {"maxComplexity": 3}"#),
        VALID_MAX_COMPLEXITY_3,
    );
}

const INVALID_MAX_COMPLEXITY_3: &[&str] = &[r"@if (cond) {
  @for (item of items; track item.id) {
    @switch (item) {
      @case ('a') {}
      @default {}
    }
  }
}"];

#[test]
fn reports_max_complexity_3() {
    insta::assert_snapshot!(invalid(
        &only("cyclomatic-complexity", r#", {"maxComplexity": 3}"#),
        INVALID_MAX_COMPLEXITY_3
    ));
}

const VALID_MAX_COMPLEXITY_3_VARIANT_MODIFIED: &[&str] = &[
    r"@if (cond) {
  @for (item of items; track item.id) {
    @switch (item) {
      @case ('a') {}
      @case ('b') {}
      @case ('c') {}
      @default {}
    }
  }
}",
    r#"<div *ngIf="a === '1'">
  <div *ngFor="let person of persons; trackBy: trackByFn">
    {{ person.name }}
    <div [ngSwitch]="person.emotion">
      <app-happy-hero    *ngSwitchCase="'happy'" [hero]="currentHero"></app-happy-hero>
      <app-sad-hero      *ngSwitchCase="'sad'"   [hero]="currentHero"></app-sad-hero>
      <app-unknown-hero  *ngSwitchDefault        [hero]="currentHero"></app-unknown-hero>
    </div>
  </div>
</div>"#,
];

#[test]
fn accepts_max_complexity_3_variant_modified() {
    assert_valid(
        &only("cyclomatic-complexity", r#", {"maxComplexity": 3, "variant": "modified"}"#),
        VALID_MAX_COMPLEXITY_3_VARIANT_MODIFIED,
    );
}

const INVALID_MAX_COMPLEXITY_3_VARIANT_MODIFIED: &[&str] = &[
    r"@if (cond1) {
  @if (cond2) {
    @for (item of items; track item.id) {
      @switch (item) {
        @case ('a') {}
        @case ('b') {}
        @case ('c') {}
        @default {}
      }
    }
  }
}",
    r#"<div *ngIf="a === '1'">
  <div *ngFor="let person of persons; trackBy: trackByFn">
    <div *ngIf="a === '1'">{{ person.name }}</div>
    <div [ngSwitch]="person.emotion">
      <app-happy-hero    *ngSwitchCase="'happy'"    [hero]="currentHero"></app-happy-hero>
      <app-sad-hero      *ngSwitchCase="'sad'"      [hero]="currentHero"></app-sad-hero>
      <app-unknown-hero  *ngSwitchDefault           [hero]="currentHero"></app-unknown-hero>
    </div>
  </div>
</div>"#,
];

#[test]
fn reports_max_complexity_3_variant_modified() {
    insta::assert_snapshot!(invalid(
        &only("cyclomatic-complexity", r#", {"maxComplexity": 3, "variant": "modified"}"#),
        INVALID_MAX_COMPLEXITY_3_VARIANT_MODIFIED
    ));
}

const INVALID_MAX_COMPLEXITY_6: &[&str] = &[r#"<div [fakeDirective]="'test'"></div>
<ng-template ngFor let-person [ngForOf]="persons" let-i="index">
  {{ person.name }}
</ng-template>
<ng-template [ngIf]="a === '1'">
  something here
</ng-template>
<div *ngIf="a === '1'">
  <div *ngFor="let person of persons; trackBy: trackByFn">
    <div *ngIf="a === '1'">{{ person.name }}</div>
    <div [ngSwitch]="person.emotion">
      <app-happy-hero    *ngSwitchCase="'happy'"    [hero]="currentHero"></app-happy-hero>
      <app-sad-hero      *ngSwitchCase="'sad'"      [hero]="currentHero"></app-sad-hero>
      <app-confused-hero *ngSwitchCase="'confused'" [hero]="currentHero"></app-confused-hero>
      <app-unknown-hero  *ngSwitchDefault           [hero]="currentHero"></app-unknown-hero>
    </div>
  </div>
</div>"#];

#[test]
fn reports_max_complexity_6() {
    insta::assert_snapshot!(invalid(
        &only("cyclomatic-complexity", r#", {"maxComplexity": 6}"#),
        INVALID_MAX_COMPLEXITY_6
    ));
}
