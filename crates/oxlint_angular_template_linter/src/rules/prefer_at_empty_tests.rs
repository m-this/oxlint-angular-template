//! The cases of angular-eslint 22.9.0.

use super::super::tests::{assert_valid, invalid, only};

const VALID_DEFAULT: &[&str] = &[
    "@for (item of items; track $index) {}",
    "@for (item of items; track $index) {} @empty {}",
    r"@if (alpha.length > 0) {
  @for (item of beta; track $index) {}
} @else {
  No items
}",
    r"@if (items.length > 0) {
  Items:
  @for (item of items; track $index) {}
} @else {
  No items
}",
    r"@if (items.length === 0) {
  No items
} @else {
  Items:
  @for (item of items; track $index) {}
}",
    r"@if (items.length > 0) {
  @for (item of items; track $index) {}
  Total: {{ $count }}
} @else {
  No items
}",
    r"@if (items.length === 0) {
  No items
} @else {
  @for (item of items; track $index) {}
  Total: {{ $count }}
}",
    r"@if (items.length > 0) {
  @for (item of items; track $index) {}
}
@if (items.length > 0) {
  Not empty
}",
    r"@if (items.length > 0) {
  @for (item of items; track $index) {}
}
---
@if (items.length === 0) {
  Not empty
}",
    r"@for (item of items; track $index) {}
---
@if (items.length === 0) {
  Not empty
}",
    r"@for (item of items; track $index) {}
@if (items.length > 0) {
  Not empty
}",
    r"@if (items.length > 0) {
  Not empty
}
@for (item of items; track $index) {}",
    r"@if (beta.length > 0) {
  @for (item of alpha; track $index) {}
  @for (item of beta; track $index) {}
} @else {
  Empty
}",
    r"@for (item of items; track item) {}
@if (!(items).length; as isEmpty) { {{ isEmpty }} }",
];

#[test]
fn accepts_default() {
    assert_valid(&only("prefer-at-empty", ""), VALID_DEFAULT);
}

const INVALID_DEFAULT: &[&str] = &[
    r"@for (item of items; track $index) {}
@if (items.length === 0) {
  No items
}",
    r"@for (item of items; track $index) {}
@if (items.length == 0) {
  No items
}",
    r"@for (item of items; track $index) {}
@if (0 === items.length) {
  No items
}",
    r"@for (item of items; track $index) {}
@if (0 == items.length) {
  No items
}",
    r"@for (item of items; track $index) {}
@if (!items.length) {
  No items
}",
    r"@if (items.length === 0) {
  No items
}
@for (item of items; track $index) {}",
    r"@if (items.length == 0) {
  No items
}
@for (item of items; track $index) {}",
    r"@if (0 === items.length) {
  No items
}
@for (item of items; track $index) {}",
    r"@if (0 == items.length) {
  No items
}
@for (item of items; track $index) {}",
    r"@if (!items.length) {
  No items
}
@for (item of items; track $index) {}",
    r"@if (items.length > 0) {
  @for (item of items; track $index) {}
} @else {
  No items
}",
    r"@if (items.length !== 0) {
  @for (item of items; track $index) {}
} @else {
  No items
}",
    r"@if (items.length != 0) {
  @for (item of items; track $index) {}
} @else {
  No items
}",
    r"@if (0 < items.length) {
  @for (item of items; track $index) {}
} @else {
  No items
}",
    r"@if (0 !== items.length) {
  @for (item of items; track $index) {}
} @else {
  No items
}",
    r"@if (0 != items.length) {
  @for (item of items; track $index) {}
} @else {
  No items
}",
    r"@if (items.length) {
  @for (item of items; track $index) {}
} @else {
  No items
}",
    r"@if (items.length === 0) {
  No items
} @else {
  @for (item of items; track $index) {}
}",
    r"@if (items.length == 0) {
  No items
} @else {
  @for (item of items; track $index) {}
}",
    r"@if (0 === items.length) {
  No items
} @else {
  @for (item of items; track $index) {}
}",
    r"@if (0 == items.length) {
  No items
} @else {
  @for (item of items; track $index) {}
}",
    r"@if (!items.length) {
  No items
} @else {
  @for (item of items; track $index) {}
}",
    r"@if (items.length > 0) {
  @for (item of items; track $index) {}
}
@if (items.length === 0) {
  No items
}",
    r"@if (items.length === 0) {
  No items
}
@if (items.length > 0) {
  @for (item of items; track $index) {}
}",
    r"@if (items.length > 0) {
  @for (item of items; track $index) {}
} @else if (condition) {
 Condition is true
} @else {
 Condition is false
}",
    r"@for (item of items; track $index) {}
<!-- comment -->
@if (items.length === 0) {
  No items
}",
    r"<!-- The Angular compiler will ignore the space between the two blocks. -->
@for (item of items; track $index) {}
&nbsp;
@if (items.length === 0) {
  Not empty
}",
    r"@if (items.length === 0) {
  Not empty
}
@for (item of items; track $index) {}
@empty {
  Existing
}",
    r"@for (item of items; track $index) {}
@empty {
  Existing
}
@if (items.length === 0) {
  Not empty
}",
    r"@if (items.length > 0) {
  @for (item of items; track $index) {}
  @empty {
    Existing
  }
} @else {
  Empty
}",
    r"@if (items.length === 0) {
  Empty
} @else {
  @for (item of items; track $index) {}
  @empty {
    Existing
  }
}",
    r"@if (items.length === 0) {
  Empty
} @else {
  @for (item of items; track $index) {}
}",
    r"@if (items.length > 0) {
  <!-- before -->
  @for (item of items; track $index) {}
  <!-- after -->
} @else {
  Empty
}",
    r"@if (items.length === 0) {
  Empty
} @else {
  <!-- before -->
  @for (item of items; track $index) {}
  <!-- after -->
}",
    r"@for (evt of eventQueue(); track evt) {
  {{ evt }}
}
@if (eventQueue().length === 0) {
  Awaiting app bootstrap...
}",
];

#[test]
fn reports_default() {
    insta::assert_snapshot!(invalid(&only("prefer-at-empty", ""), INVALID_DEFAULT));
}
