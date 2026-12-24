//! The cases of angular-eslint 22.9.0.

use super::super::tests::{assert_valid, invalid, only};

const VALID_DEFAULT: &[&str] = &[
    r#"<my-component type="text" [name]="foo">With some content</my-component>"#,
    "<my-component />",
    r#"<my-component
  *ngIf="condition"
  type="text"
  [name]="foo"
  [items]="items" />"#,
    "<img />",
    r#"<img src="foo" *ngIf="condition" />"#,
    "<slot></slot><math></math><rb></rb><svg></svg><template></template><selectedcontent></selectedcontent>",
    r##"<svg>
  <title></title>
  <use href="#icon"></use>
  <path d=""></path>
</svg>"##,
    "<math><mi></mi></math>",
    "<div></div>",
    "<DIV></DIV>",
    r#"<div *ngIf="condition"></div>"#,
    r#"<th scope="col"></th>"#,
    r#"<th *ngIf="condition" scope="col"></th>"#,
    "<ng-template/>",
    "<ng-template>Content</ng-template>",
    "<ng-content/>",
    r#"<ng-content select="my-selector" />"#,
    "<ng-content>Fallback content</ng-content>",
    "<ng-content>&nbsp;</ng-content>",
    "<NG-CONTENT>&nbsp;</NG-CONTENT>",
    "<ng-content> <!-- comment --> </ng-content>",
    r#"<ng-content
     select="content"
   >
    <p>Fallback content</p>
  </ng-content>"#,
    r#"<ng-content select="[slot='icon-only']">
    <ng-content select="[slot=text]" />
  </ng-content>"#,
    r#"<ng-content select="[slot='foo>bar']" />"#,
    r#"<ng-content select="[slot='foo>bar']">Fallback</ng-content>"#,
    "<ng-container>&nbsp;</ng-container>",
    "<my-component>  <!-- not empty -->  </my-component>",
];

#[test]
fn accepts_default() {
    assert_valid(&only("prefer-self-closing-tags", ""), VALID_DEFAULT);
}

const INVALID_DEFAULT: &[&str] = &[
    "<my-component></my-component>",
    r#"<my-component *ngIf="condition" type="text" [name]="foo"></my-component>"#,
    r#"<my-component
  type="text"
  [name]="foo"
  [items]="items">
</my-component>"#,
    r#"<my-component
  type="text"
  [name]="foo"
  [items]="items"
></my-component>"#,
    "<ng-template></ng-template>",
    "<ng-template> </ng-template>",
    "<ng-content></ng-content>",
    r#"<ng-content
  selector="my-selector"
></ng-content>"#,
    r"<ng-content>
</ng-content>",
    r#"<ng-content select="foo>bar">
</ng-content>"#,
];

#[test]
fn reports_default() {
    insta::assert_snapshot!(invalid(&only("prefer-self-closing-tags", ""), INVALID_DEFAULT));
}
