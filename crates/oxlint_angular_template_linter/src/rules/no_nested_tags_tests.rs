//! The cases of angular-eslint 22.9.0.

use super::super::tests::{assert_valid, invalid, only};

const VALID_DEFAULT: &[&str] = &[
    "<a></a>",
    "<a></a><a></a>",
    "<A></A><A></A>",
    "<p></p>",
    "<p></p><p></p>",
    r"<p>
  Text
  <ng-template #content>
    <p>Text</p>
  </ng-template>
</p>",
    "<a><ng-template><a></a></ng-template></a>",
];

#[test]
fn accepts_default() {
    assert_valid(&only("no-nested-tags", ""), VALID_DEFAULT);
}

const INVALID_DEFAULT: &[&str] = &[
    "<a><a></a></a>",
    "<a><A></A></a>",
    "<p>@if(true) {<p></p>}</p>",
    r#"<a><a *ngFor="let item of items"></a></a>"#,
    "<p><ng-container><p></p></ng-container></p>",
    r"<a><div><div><div><div><div><div><div><div><div><div><div><div><div><div><div><div><div><div><div><div>
  <a>fail</a>
</div></div></div></div></div></div></div></div></div></div></div></div></div></div></div></div></div></div></div></div></a>",
];

#[test]
fn reports_default() {
    insta::assert_snapshot!(invalid(&only("no-nested-tags", ""), INVALID_DEFAULT));
}
