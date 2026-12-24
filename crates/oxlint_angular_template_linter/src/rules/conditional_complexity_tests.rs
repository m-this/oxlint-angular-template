//! The cases of angular-eslint 22.9.0.

use super::super::tests::{assert_valid, invalid, only};

const VALID_DEFAULT: &[&str] = &[
    r#"<div *ngIf="a === '1' || b === '2' && c.d !== e">Content</div>
<div *ngIf="isValid; then thenTemplateRef; else elseTemplateRef">Content</div>
<ng-template #thenTemplateRef>thenTemplateRef</ng-template>
<ng-template #elseTemplateRef>elseTemplateRef</ng-template>
<div [class.mw-100]="test === 7"></div>
<div [attr.aria-label]="testing === 'ab' ? 'bc' : 'de'"></div>
<div [attr.custom-attr]="'test345' | appPipe"></div>"#,
    r#"<div class="col" id="one-two-three-four-five-six-seven-eight-{{9}}"></div>"#,
    "<aside [@slideInLeftOnEnter]>Sidebar Stuff</aside>",
    r#"<div [@fadeIn]="isVisible">Content</div>"#,
    r#"<section [@animationName]="animationState">Animated Section</section>"#,
];

#[test]
fn accepts_default() {
    assert_valid(&only("conditional-complexity", ""), VALID_DEFAULT);
}

const INVALID_DEFAULT: &[&str] = &[
    r#"<div *ngIf="a === '3' || (b === '3' && c.d !== '1' && e.f !== '6' && q !== g)">
  Content
</div>"#,
    r#"<div [class.px-4]="a <= b || (b > c && c >= d && d < e)">
  Content
</div>"#,
    r#"<div [class.my-2]="a === 'x' ? v === c : b === 3 ? 0 : c > 3 && d === 9 ? 9 : 'xa'">
  Content
</div>"#,
    "{{ test.xyz }} {{ ab > 2 && cd === 9 && control?.invalid && (control.touched || (showOnDirty && control.dirty)) ? 'some value' : 'another value' }} {{ control.touched }}",
];

#[test]
fn reports_default() {
    insta::assert_snapshot!(invalid(&only("conditional-complexity", ""), INVALID_DEFAULT));
}

const VALID_MAX_COMPLEXITY_9: &[&str] =
    &[r#"<div *ngIf="a === '3' || (b === '3' && c.d !== '1' && e.f !== '6' && q !== g)">
  Content
</div>"#];

#[test]
fn accepts_max_complexity_9() {
    assert_valid(
        &only("conditional-complexity", r#", {"maxComplexity": 9}"#),
        VALID_MAX_COMPLEXITY_9,
    );
}

const VALID_MAX_COMPLEXITY_2: &[&str] = &[
    r"@if (a && b && c) {
  First
} @else if (d) {
  Second
} @else {
  Third
}",
    r"@if (a) {
  First
} @else if (b && c && d) {
  Second
} @else {
  Third
}",
    r"@switch (a && b && c) {
  @case (true) {
    Content
  }
}",
    "@let isReady = a && b && c;",
    r"@boundary {
  <app-widget />
} @error (when a && b && c) {
  First fallback
} @error {
  Second fallback
}",
];

#[test]
fn accepts_max_complexity_2() {
    assert_valid(
        &only("conditional-complexity", r#", {"maxComplexity": 2}"#),
        VALID_MAX_COMPLEXITY_2,
    );
}

const INVALID_MAX_COMPLEXITY_2: &[&str] = &[
    r#"<ng-container *ngIf="control && control.invalid && (control.touched || (showOnDirty && control.dirty)) && control.errors | keys as errorKeys">
  {{ errorKeys }}
</ng-container>"#,
    r"@if (a && b && c && d; as result) {
  {{ result }}
}",
    r"@if ((a && b && c && d) | async; as result) {
  {{ result }}
}",
    r"@if (a) {
  First
} @else if (b && c && d && e) {
  Second
} @else {
  Third
}",
    r"@switch (a && b && c && d) {
  @case (true) {
    Content
  }
}",
    "@let isReady = a && b && c && d;",
    r"@boundary {
  <app-widget />
} @error (when a && b && c && d) {
  First fallback
} @error {
  Second fallback
}",
    r"@boundary {
  <app-widget />
} @error (when isRetryable($error) && a) {
  First fallback
} @error (when (a && b && c && d) | async; let e = $error) {
  {{ e }}
}",
];

#[test]
fn reports_max_complexity_2() {
    insta::assert_snapshot!(invalid(
        &only("conditional-complexity", r#", {"maxComplexity": 2}"#),
        INVALID_MAX_COMPLEXITY_2
    ));
}

const VALID_MAX_COMPLEXITY_1: &[&str] = &[r"@if (a) {
  First
} @else {
  Second
}"];

#[test]
fn accepts_max_complexity_1() {
    assert_valid(
        &only("conditional-complexity", r#", {"maxComplexity": 1}"#),
        VALID_MAX_COMPLEXITY_1,
    );
}

const INVALID_MAX_COMPLEXITY_3: &[&str] = &[
    r#"<ng-container *ngIf="control && control.invalid && (control.touched || (showOnDirty && control.dirty))">
  Content
</ng-container>"#,
    r#"<ng-container
  *ngIf="(control | isDefined) && control.invalid && (control.touched || (showOnDirty && control.dirty))">
  Content
</ng-container>"#,
];

#[test]
fn reports_max_complexity_3() {
    insta::assert_snapshot!(invalid(
        &only("conditional-complexity", r#", {"maxComplexity": 3}"#),
        INVALID_MAX_COMPLEXITY_3
    ));
}
