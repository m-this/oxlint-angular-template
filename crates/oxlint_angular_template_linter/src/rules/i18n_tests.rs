//! The cases of angular-eslint 22.9.0.

use super::super::tests::{assert_valid, invalid, only};

const VALID_DEFAULT: &[&str] = &[
    r#"<div>
  <span i18n="@@custom-id">Some text to translate</span>
</div>"#,
    r#"<div>
  <span class="red" i18n="@@custom-id">
    Some text to translate
  </span>
</div>"#,
    "<div>-{{data_from_backend}}</div>",
    "<div>1{{data_from_backend}}</div>",
    "<div>-1{{data_from_backend}}</div>",
    r#"<a
  mat-button
  ngClass="class"
  routerLink="exclusions"
  i18n="@@keywording.tools.exclusions"
>
  Exclusions
</a>"#,
    r"<ng-template #errorMessage>
  {{ error.title }}
</ng-template>",
    r#"<ng-container i18n="@@description">
  { value, plural, =0 {No elements} =1 {111} }
</ng-container>"#,
    r#"<ng-container i18n="@@description">
  { value, plural, =0 {<div>No elements</div>} =1 {111} }
</ng-container>"#,
    r#"<mat-option *ngFor="let mode of modes" [value]="mode.id" i18n="@@option">
  {mode.name, select, mode {mode} other { {{mode.name}} } }
</mat-option>"#,
    r#"<ng-container ngProjectAs="top">&ngsp;</ng-container>"#,
    r#"<div label="1">
  <div matBadge="&#8288;">5</div>
</div>"#,
    r#"<div ariaselected="0"></div>
<div>+</div>
<span>&nbsp;</span>
<span>123</span>
<ng-content select=".content-area"></ng-content>
<ul i18n="@@list">
  <li>ItemA</li>
  <li>ItemB</li>
  <li>ItemC</li>
</ul>
 <ng-template i18n="@@asd">
  <div>ItemA</div>
  <div>ItemB</div>
  <div>ItemC</div>
</ng-template>"#,
    r#"<ng-template i18n="@@foo"><p *ngIf="condition">Text</p></ng-template>"#,
    r#"<ng-template
  [ngIf]="userGroups?.length > 0"
  [ngIfElse]="noTeamsTmpl"
  i18n="@@cu-user-list__no-matching-users-groups"
>
  No people or teams matched your search
</ng-template>
<ng-template i18n="@@cu-user-list__no-matching-users" #noTeamsTmpl>
  No people matched your search
</ng-template>"#,
    r#"<ng-template i18n="@@test">
  Text{{ Bound }}
</ng-template>"#,
    r#"<ng-template i18n="@@icu">
  Updated: {minutes, plural, =0 {just now} =1 {one minute ago} other
  {{{minutes}} minutes ago by {gender, select, male {male} female {female} other
  {other}}}}
</ng-template>"#,
    r#"<div i18n="@@foo">
    @if (a > b) {
      <span>{{a}} is greater than {{b}}</span>
    } @else if (b > a) {
      <span>{{a}} is less than {{b}}</span>
    } @else {
      <span>{{a}} is equal to {{b}}</span>
    }
</div>"#,
    r#"<ng-template i18n="@@foo">
    @if (a > b) {
      <span>{{a}} is greater than {{b}}</span>
    } @else if (b > a) {
      <span>{{a}} is less than {{b}}</span>
    } @else {
      <span>{{a}} is equal to {{b}}</span>
    }
</ng-template>"#,
    r#"<div i18n="@@foo">
    @for (item of items; track item.id) {
      <span>{{ item.name }}</span>
    } @empty {
      <span>There are no items.</span>
    }
</div>"#,
    r#"<ng-template i18n="@@foo">
    @for (item of items; track item.id) {
      <span>Item: {{ item.name }}</span>
    } @empty {
      <span>There are no items.</span>
    }
</ng-template>"#,
    r#"<div i18n="@@foo">
    @switch (condition) {
      @case (caseA) {
        <span>Case A.</span>
      }
      @case (caseB) {
        <span>Case B.</span>
      }
      @default {
        <span>Default case.</span>
      }
    }
</div>"#,
    r#"<ng-template i18n="@@foo">
    @switch (condition) {
      @case (caseA) {
        <span>Case A.</span>
      }
      @case (caseB) {
        <span>Case B.</span>
      }
      @default {
        <span>Default case.</span>
      }
    }
</ng-template>"#,
    r#"<div i18n="@@foo">
    @defer {
      <p>Large component:</p> <large-component />
    } @loading {
      <p>Loading...</p>
    } @error {
      <p>Error</p>
    } @placeholder (minimum 500ms) {
      <p>Placeholder content</p>
    }
</div>"#,
    r#"<ng-template i18n="@@foo">
    @defer {
      <p>Large component:</p> <large-component />
    } @loading {
      <p>Loading...</p>
    } @error {
      <p>Error</p>
    } @placeholder (minimum 500ms) {
      <p>Placeholder content</p>
    }
</ng-template>"#,
    r#"<ng-container i18n="@@foo">
  Foo @if (bar) { Bar <a>Bam</a> }
</ng-container>"#,
];

#[test]
fn accepts_default() {
    assert_valid(&only("i18n", ""), VALID_DEFAULT);
}

const INVALID_DEFAULT: &[&str] = &[
    r#"<div tooltip="This requires translation"></div>"#,
    "{ value, plural, =0 {No elements} =1 {111} }",
    r#"<p>Lorem ipsum <em i18n="@@dolor">dolor</em> sit amet.</p>"#,
    r#"<div tooltip="This requires translation" i18n-tooltip></div>"#,
    r#"<div
  i18n-tooltip="@@custom-id"
  tooltip="This requires translation"
  label="Custom label"
  i18n-label="@@custom-id"
></div>"#,
    r#"<div i18n-tooltip="@@custom-id" tooltip="This requires translation">
  <span i18n="@@custom-id">Some text to translate</span>
</div>"#,
    r#"<div i18n-tooltip="@@custom-id" tooltip="This requires translation">
  <span i18n="@@custom-id">Some text to translate</span>
</div>
<div i18n-label="@@custom-id" label="A label"></div>"#,
    "<ng-template>No people or teams matched your search</ng-template>",
    r#"<ng-template>Lorem ipsum <ng-template i18n="@@dolor">dolor</ng-template> sit amet.</ng-template>"#,
    r"<ng-template i18n>
  The author is {gender, select, male {male} female {female} other {other}}
</ng-template>",
    r#"<p *ngIf="condition" i18n>Text</p>"#,
    r"<div>
  @if (a > b) {
    <span>{{a}} is greater than {{b}}</span>
  } @else if (b > a) {
    <span>{{a}} is less than {{b}}</span>
  } @else {
    <span>{{a}} is equal to {{b}}</span>
  }
</div>",
    r"<div>
  @for (item of items; track item.id) {
    <span>Item: {{ item.name }}</span>
  } @empty {
     <span>There are no items.</span>
  }
</div>",
    r"<div>
  @switch (condition) {
    @case (caseA) {
      <span>Case A.</span>
    }
    @case (caseB) {
      <span>Case B.</span>
    }
    @default {
      <span>Default case.</span>
    }
  }
</div>",
    r"<div>
  @defer {
    <p>Large component:</p> <large-component />
  } @loading {
    <p>Loading...</p>
  } @error {
    <p>Error</p>
  } @placeholder (minimum 500ms) {
    <p>Placeholder content</p>
  }
</div>",
];

#[test]
fn reports_default() {
    insta::assert_snapshot!(invalid(&only("i18n", ""), INVALID_DEFAULT));
}

const VALID_CHECK_ID_FALSE_IGNORE_ATTRIBUTES: &[&str] =
    &[r#"<div tooltip="This tooltip property is ignored">
  <span i18n>Some text to translate</span>
</div>"#];

#[test]
fn accepts_check_id_false_ignore_attributes() {
    assert_valid(
        &only("i18n", r#", {"checkId": false, "ignoreAttributes": ["tooltip"]}"#),
        VALID_CHECK_ID_FALSE_IGNORE_ATTRIBUTES,
    );
}

const VALID_CHECK_TEXT_FALSE: &[&str] = &[
    r#"<div i18n-tooltip="@@tooltip.label" tooltip="This tooltip property is ignored">
  <span>Some text to translate</span>
</div>"#,
    r#"<p [ngPlural]="components">
  <ng-template ngPluralCase="1">1 component removed</ng-template>
  <ng-template ngPluralCase="1">{{components}} components removed</ng-template>
</p>"#,
];

#[test]
fn accepts_check_text_false() {
    assert_valid(&only("i18n", r#", {"checkText": false}"#), VALID_CHECK_TEXT_FALSE);
}

const VALID_IGNORE_TAGS: &[&str] =
    &[r#"<div i18n-tooltip="@@tooltip.label" tooltip="This tooltip property is ignored">
  <mat-icon>valid</mat-icon>
</div>"#];

#[test]
fn accepts_ignore_tags() {
    assert_valid(&only("i18n", r#", {"ignoreTags": ["mat-icon"]}"#), VALID_IGNORE_TAGS);
}

const VALID_BOUND_TEXT_ALLOWED_PATTERN_MY_COMPANY_UNTRANSLATABLE_NAME: &[&str] = &[r"<div>
  My company untranslatable name{{data_from_backend}}
</div>"];

#[test]
fn accepts_bound_text_allowed_pattern_my_company_untranslatable_name() {
    assert_valid(
        &only("i18n", r#", {"boundTextAllowedPattern": "My company untranslatable name"}"#),
        VALID_BOUND_TEXT_ALLOWED_PATTERN_MY_COMPANY_UNTRANSLATABLE_NAME,
    );
}

const VALID_IGNORE_TAGS_2: &[&str] = &[r#"<my-component size="s"></my-component>"#];

#[test]
fn accepts_ignore_tags_2() {
    assert_valid(&only("i18n", r#", {"ignoreTags": ["my-component"]}"#), VALID_IGNORE_TAGS_2);
}

const VALID_CHECK_ATTRIBUTES_FALSE_CHECK_ID_TRUE_CHECK_TEXT_FALSE: &[&str] =
    &[r#"<p i18n="@@customId">Lorem ipsum <em>dolor</em> sit amet.</p>"#];

#[test]
fn accepts_check_attributes_false_check_id_true_check_text_false() {
    assert_valid(
        &only("i18n", r#", {"checkAttributes": false, "checkId": true, "checkText": false}"#),
        VALID_CHECK_ATTRIBUTES_FALSE_CHECK_ID_TRUE_CHECK_TEXT_FALSE,
    );
}

const VALID_CHECK_ID_TRUE_CHECK_TEXT_TRUE: &[&str] = &[r#"<a
  mat-button
  routerLink="exclusions"
  i18n="@@keywording.tools.exclusions"
>
  Exclusions
</a>"#];

#[test]
fn accepts_check_id_true_check_text_true() {
    assert_valid(
        &only("i18n", r#", {"checkId": true, "checkText": true}"#),
        VALID_CHECK_ID_TRUE_CHECK_TEXT_TRUE,
    );
}

const VALID_CHECK_ID_FALSE: &[&str] = &[r"<span i18n>
  The author is {gender, select, male {male} female {female} other {other}}
</span>"];

#[test]
fn accepts_check_id_false() {
    assert_valid(&only("i18n", r#", {"checkId": false}"#), VALID_CHECK_ID_FALSE);
}

const INVALID_CHECK_ID_FALSE: &[&str] = &[
    r"<div>
  <ng-container>Some text&nbsp;t&#64; tr1nslate</ng-container>
</div>",
    r"<div>
  <ng-template>Some text&nbsp;t&#64; tr1nslate</ng-template>
</div>",
];

#[test]
fn reports_check_id_false() {
    insta::assert_snapshot!(invalid(
        &only("i18n", r#", {"checkId": false}"#),
        INVALID_CHECK_ID_FALSE
    ));
}

const VALID_CHECK_ATTRIBUTES_FALSE_CHECK_ID_FALSE_CHECK_TEXT_FALSE: &[&str] =
    &[r#"<div tooltip="This requires translation"></div>
<div>
  <span i18n label="valid with i18n">Some text to translate</span>
</div>
<div tooltip="This requires translation" i18n-tooltip></div>
<div>
  <ng-container>Some text&nbsp;t&#64; tr1nslate</ng-container>
</div>
<div>
  <span>-{{data_from_backend}}</span>
</div>"#];

#[test]
fn accepts_check_attributes_false_check_id_false_check_text_false() {
    assert_valid(
        &only("i18n", r#", {"checkAttributes": false, "checkId": false, "checkText": false}"#),
        VALID_CHECK_ATTRIBUTES_FALSE_CHECK_ID_FALSE_CHECK_TEXT_FALSE,
    );
}

const VALID_CHECK_ID_FALSE_REQUIRE_DESCRIPTION_TRUE: &[&str] = &[
    r#"<h1 i18n="An introduction header for this sample">Hello i18n!</h1>"#,
    r#"<h1 i18n="An introduction header for this sample" i18n-title="Title of the sample" title="Translated title">
  Hello i18n!
</h1>"#,
    r#"<img
  [src]="logo"
  i18n-title="Logo for the app"
  title="App Logo"
  i18n-alt="Translated alt logo"
  alt="Alternate logo"
/>"#,
];

#[test]
fn accepts_check_id_false_require_description_true() {
    assert_valid(
        &only("i18n", r#", {"checkId": false, "requireDescription": true}"#),
        VALID_CHECK_ID_FALSE_REQUIRE_DESCRIPTION_TRUE,
    );
}

const INVALID_CHECK_ID_FALSE_REQUIRE_DESCRIPTION_TRUE: &[&str] = &[
    "<h1 i18n>Hello</h1>",
    r#"<span i18n="A balloon that displays data" data-balloon="Translated title" i18n-data-balloon>
  Hello
</span>"#,
];

#[test]
fn reports_check_id_false_require_description_true() {
    insta::assert_snapshot!(invalid(
        &only("i18n", r#", {"checkId": false, "requireDescription": true}"#),
        INVALID_CHECK_ID_FALSE_REQUIRE_DESCRIPTION_TRUE
    ));
}

const VALID_REQUIRE_DESCRIPTION_TRUE: &[&str] = &[
    r#"<h1 i18n="An introduction header for this sample@@custom-id">Hello i18n!</h1>"#,
    r#"<h1 i18n="An introduction header for this sample@@custom-id" i18n-title="Title of the sample@@title-id" title="Translated title">
  Hello i18n!
</h1>"#,
];

#[test]
fn accepts_require_description_true() {
    assert_valid(
        &only("i18n", r#", {"requireDescription": true}"#),
        VALID_REQUIRE_DESCRIPTION_TRUE,
    );
}

const INVALID_REQUIRE_DESCRIPTION_TRUE: &[&str] = &[
    r#"<h1 i18n="@@custom-id">Hello</h1>"#,
    r#"<h1 i18n="Title of the sample@@custom-id" i18n-title="@@title-id" title="Translated title">
  Hello
</h1>"#,
];

#[test]
fn reports_require_description_true() {
    insta::assert_snapshot!(invalid(
        &only("i18n", r#", {"requireDescription": true}"#),
        INVALID_REQUIRE_DESCRIPTION_TRUE
    ));
}

const VALID_CHECK_DUPLICATE_ID_FALSE: &[&str] =
    &[r#"<span i18n="@@custom-id">Some text to translate</span>
<span i18n="@@custom-id">Some text to translate</span>"#];

#[test]
fn accepts_check_duplicate_id_false() {
    assert_valid(&only("i18n", r#", {"checkDuplicateId": false}"#), VALID_CHECK_DUPLICATE_ID_FALSE);
}

const VALID_CHECK_ID_FALSE_REQUIRE_DESCRIPTION_TRUE_REQUIRE_MEANING_TRUE: &[&str] =
    &[r#"<h1 i18n="site header|An introduction header for this sample">Hello i18n!</h1>"#];

#[test]
fn accepts_check_id_false_require_description_true_require_meaning_true() {
    assert_valid(
        &only(
            "i18n",
            r#", {"checkId": false, "requireDescription": true, "requireMeaning": true}"#,
        ),
        VALID_CHECK_ID_FALSE_REQUIRE_DESCRIPTION_TRUE_REQUIRE_MEANING_TRUE,
    );
}

const INVALID_CHECK_ID_FALSE_REQUIRE_DESCRIPTION_TRUE_REQUIRE_MEANING_TRUE: &[&str] = &[
    r#"<h1 i18n="An introduction header for this sample">Hello</h1>"#,
    r#"<h1 i18n="|An introduction header for this sample">Hello</h1>"#,
];

#[test]
fn reports_check_id_false_require_description_true_require_meaning_true() {
    insta::assert_snapshot!(invalid(
        &only(
            "i18n",
            r#", {"checkId": false, "requireDescription": true, "requireMeaning": true}"#
        ),
        INVALID_CHECK_ID_FALSE_REQUIRE_DESCRIPTION_TRUE_REQUIRE_MEANING_TRUE
    ));
}

const VALID_CHECK_ID_FALSE_REQUIRE_MEANING_TRUE: &[&str] =
    &[r#"<h1 i18n="site header|">Hello i18n!</h1>"#];

#[test]
fn accepts_check_id_false_require_meaning_true() {
    assert_valid(
        &only("i18n", r#", {"checkId": false, "requireMeaning": true}"#),
        VALID_CHECK_ID_FALSE_REQUIRE_MEANING_TRUE,
    );
}

const INVALID_CHECK_ID_FALSE_REQUIRE_MEANING_TRUE: &[&str] = &["<h1 i18n>Hello</h1>"];

#[test]
fn reports_check_id_false_require_meaning_true() {
    insta::assert_snapshot!(invalid(
        &only("i18n", r#", {"checkId": false, "requireMeaning": true}"#),
        INVALID_CHECK_ID_FALSE_REQUIRE_MEANING_TRUE
    ));
}

const VALID_REQUIRE_MEANING_TRUE: &[&str] =
    &[r#"<h1 i18n="site header|@@custom-id">Hello i18n!</h1>"#];

#[test]
fn accepts_require_meaning_true() {
    assert_valid(&only("i18n", r#", {"requireMeaning": true}"#), VALID_REQUIRE_MEANING_TRUE);
}

const VALID_IGNORE_TAGS_3: &[&str] = &[r#"<ng-template>Let's ignore "ng-template"</ng-template>"#];

#[test]
fn accepts_ignore_tags_3() {
    assert_valid(&only("i18n", r#", {"ignoreTags": ["ng-template"]}"#), VALID_IGNORE_TAGS_3);
}

const VALID_ALLOW_MARKUP_IN_CONTENT_FALSE_CHECK_ID_FALSE: &[&str] = &[
    r"<div>
</div>",
    r"<div i18n>
  Text to translate{{ Bound }}
</div>",
    r"<ng-template i18n>
  Text to translate{{ Bound }}
</ng-template>",
    r"<div i18n>
  { value, plural, =0 {No elements} =1 {111} }
</div>",
    r"<div i18n>
  { value, plural, =0 {<div>No elements</div>} =1 {111} }
</div>",
];

#[test]
fn accepts_allow_markup_in_content_false_check_id_false() {
    assert_valid(
        &only("i18n", r#", {"allowMarkupInContent": false, "checkId": false}"#),
        VALID_ALLOW_MARKUP_IN_CONTENT_FALSE_CHECK_ID_FALSE,
    );
}

const INVALID_ALLOW_MARKUP_IN_CONTENT_FALSE_CHECK_ID_FALSE: &[&str] = &[
    r"<div i18n>
  Text to translate
  <foo></foo>
</div>",
    r"<ng-template i18n>
  Text to translate
  <foo></foo>
</ng-template>",
];

#[test]
fn reports_allow_markup_in_content_false_check_id_false() {
    insta::assert_snapshot!(invalid(
        &only("i18n", r#", {"allowMarkupInContent": false, "checkId": false}"#),
        INVALID_ALLOW_MARKUP_IN_CONTENT_FALSE_CHECK_ID_FALSE
    ));
}

const INVALID_IGNORE_TAGS_4: &[&str] = &[
    r"<div>
  <span>test{{data_from_backend}}</span>
</div>",
    r#"<h3 i18n="@@myId">Hello</h3>
<p i18n="@@myId">Good bye</p>"#,
    r#"<h1 i18n="@@uniqueId">Title</h1>
<h3 i18n="@@myId">Hello</h3>
<p i18n="@@myId">Good bye</p>"#,
    r#"<h3 i18n="@@myId">Hello</h3>
<ng-template i18n="@@myId">Good bye</ng-template>"#,
];

#[test]
fn reports_ignore_tags_4() {
    insta::assert_snapshot!(invalid(
        &only("i18n", r#", {"ignoreTags": []}"#),
        INVALID_IGNORE_TAGS_4
    ));
}

const INVALID_CHECK_ATTRIBUTES_FALSE: &[&str] = &[
    "{ value, plural, =0 {<div>No elements</div>} =1 {111} }",
    "{ value, plural, =0 {<ng-template>No elements</ng-template>} =1 {111} }",
];

#[test]
fn reports_check_attributes_false() {
    insta::assert_snapshot!(invalid(
        &only("i18n", r#", {"checkAttributes": false}"#),
        INVALID_CHECK_ATTRIBUTES_FALSE
    ));
}

const INVALID_IGNORE_ATTRIBUTES: &[&str] = &[
    r#"<div>
  <span i18n label="label is ignored in 'ignoreAttributes'">
    Missing custom ID
  </span>
</div>"#,
    r#"<div
  tooltip="This requires translation"
  i18n-placeholder
  placeholder="More translation, please"
  class="red"
>
  <div
    *ngIf="true"
    width="100px"
    label="Templates need translation too."
  >
    <span i18n label="label is ignored in 'ignoreAttributes'">
      Missing custom ID
    </span>
  </div>
  <ng-template i18n="@@template">
    <div>test{{binding}}</div>
  </ng-template>
</div>"#,
];

#[test]
fn reports_ignore_attributes() {
    insta::assert_snapshot!(invalid(
        &only("i18n", r#", {"ignoreAttributes": ["span[label]"]}"#),
        INVALID_IGNORE_ATTRIBUTES
    ));
}

const INVALID_REQUIRE_DESCRIPTION_TRUE_CHECK_ID_FALSE: &[&str] =
    &[r#"<img [src]="logo" i18n-title title="App Logo" i18n-alt="App logo" alt="App Logo"/>"#];

#[test]
fn reports_require_description_true_check_id_false() {
    insta::assert_snapshot!(invalid(
        &only("i18n", r#", {"requireDescription": true, "checkId": false}"#),
        INVALID_REQUIRE_DESCRIPTION_TRUE_CHECK_ID_FALSE
    ));
}

const INVALID_REQUIRE_DESCRIPTION_TRUE_REQUIRE_MEANING_TRUE: &[&str] =
    &[r#"<h1 i18n="An introduction header for this sample@@custom-id">Hello</h1>"#];

#[test]
fn reports_require_description_true_require_meaning_true() {
    insta::assert_snapshot!(invalid(
        &only("i18n", r#", {"requireDescription": true, "requireMeaning": true}"#),
        INVALID_REQUIRE_DESCRIPTION_TRUE_REQUIRE_MEANING_TRUE
    ));
}
