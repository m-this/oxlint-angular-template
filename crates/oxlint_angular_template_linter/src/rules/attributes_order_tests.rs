//! The cases of angular-eslint 22.9.0.

use super::super::tests::{assert_valid, invalid, only};

const VALID_DEFAULT: &[&str] = &[
    r#"<input class="card" [value]="foo" (valueChange)="handleValueChange($event)">"#,
    r#"<input *ngIf="flag" #inputRef id="input" class="className" [binding]="true" [(ngModel)]="model" (output)="handleOutput($event)">"#,
    r#"<input *ngIf="flag" (output)="handleOutput($event)">"#,
    r#"<input *ngIf="flag" required>"#,
    r#"<input [(ngModel)]="model">"#,
    r#"<input [(ngModel)]="model" (ngModelChange)="onChange($event)">"#,
    "<ng-template></ng-template>",
    "<NG-TEMPLATE></NG-TEMPLATE>",
    "<ng-template #Template><div></div></ng-template>",
    r#"<ng-template #Template i18n="@@test"><div>a</div></ng-template>"#,
    r#"<ng-template [ngIf]="condition" [ngIfThen]="If" [ngIfElse]="Else"><div></div></ng-template>"#,
    r#"<ng-template i18n="@@test" [ngIf]="condition" [ngIfThen]="If" [ngIfElse]="Else"><div></div></ng-template>"#,
    "<ng-template #Template let-value><div></div></ng-template>",
    r#"<ng-template #Template let-value i18n="@@test">c</ng-template>"#,
    r#"<div test1="test1" test2="test2"></div>"#,
    r#"<div i18n="@@test" test1="test1" test2="test2"></div>"#,
    r#"<div i18n="@@test" test1="test1" i18n-test1="@@TEST1" test2="test2" i18n-test2="@@TEST2"></div>"#,
    r#"<div test1="test1" i18n-test1="@@TEST1" test2="test2" i18n-test2="@@TEST2"></div>"#,
    r#"<div beta="" [alpha]="" i18n-alpha="a" [gamma]="" i18n-gamma="g"></div>"#,
    r#"<svg><ng-template #Template let-value><line x1="1" x2="2" y1="3" y2="4"></line></ng-template></svg>"#,
    r#"<div beta="b" alpha="{{ a }}"></div>"#,
    r#"<ng-template foo="f" let-value><div></div></ng-template>"#,
    r#"<button title="Hi {{ name }}" i18n-title type="button"></button>"#,
    r#"<button type="button" [title]="label" i18n-title></button>"#,
    r#"<div [id]="id" [(title)]="label" i18n-title></div>"#,
    r#"<div (i18n-save)="go()" on-click="go()"></div>"#,
];

#[test]
fn accepts_default() {
    assert_valid(&only("attributes-order", ""), VALID_DEFAULT);
}

const INVALID_DEFAULT: &[&str] = &[
    r#"<div on-click="go()" id="a" title="i18n-"></div>"#,
    r#"<input #inputRef *ngIf="flag" class="className">"#,
    r#"<input *ngIf="flag" class="className" #inputRef [binding]="true" [(ngModel)]="model" (output)="handleOutput($event)">"#,
    r#"<input *ngFor="inputs" [binding]="true" class="className" (output)="handleOutput($event)">"#,
    r#"<input *ngIf="flag" #inputRef class="className" [(ngModel)]="model" [binding]="true" (output)="handleOutput($event)">"#,
    r#"<input *ngIf="flag" #inputRef class="className" (output)="handleOutput($event)" [binding]="true">"#,
    r#"<input
  [(ngModel)]="model"
  *ngIf="flag"
  #inputRef
  id="input"
  class="className"
  (output)="handleOutput($event)"
  [binding]="true">"#,
    r#"<ng-container (click)="bar = []" id="issue" *ngFor="let foo of bar"></ng-container>"#,
    r#"<ng-container (click)="bar = []" id="issue" *ngFor="let foo of bar; index as i; first as isFirst"></ng-container>"#,
    r#"<div id="id" *ngIf="bar as foo"></div>"#,
    r#"<div id="id" *ngIf="condition then foo else bar"></div>"#,
    r#"<div class="abc" *structuralDirective></div>"#,
    r#"<div [delta]="d" beta="b" alpha="{{ a }}"></div>"#,
    r#"<button type="button" [disabled]="busy" title="Hi {{ name }}" i18n-title></button>"#,
    r#"<button [title]="label" i18n-title type="button"></button>"#,
];

#[test]
fn reports_default() {
    insta::assert_snapshot!(invalid(&only("attributes-order", ""), INVALID_DEFAULT));
}

const VALID_ALPHABETICAL_TRUE_ORDER: &[&str] = &[
    r#"<div alpha="a" beta="b" gamma="g"></div>"#,
    r#"<div alpha="a" i18n-alpha="a18n" beta="b" i18n-beta="b18n" gamma="g" i18n-gamma="g18n"></div>"#,
];

#[test]
fn accepts_alphabetical_true_order() {
    assert_valid(
        &only(
            "attributes-order",
            r#", {"alphabetical": true, "order": ["STRUCTURAL_DIRECTIVE", "TEMPLATE_REFERENCE", "ATTRIBUTE_BINDING", "INPUT_BINDING", "TWO_WAY_BINDING", "OUTPUT_BINDING"]}"#,
        ),
        VALID_ALPHABETICAL_TRUE_ORDER,
    );
}

const VALID_ALPHABETICAL_TRUE_ORDER_2: &[&str] =
    &[r#"<div alpha="a" beta="{{ b }}" (gamma)="g()" [delta]="d"></div>"#];

#[test]
fn accepts_alphabetical_true_order_2() {
    assert_valid(
        &only(
            "attributes-order",
            r#", {"alphabetical": true, "order": ["ATTRIBUTE_BINDING", "OUTPUT_BINDING", "INPUT_BINDING", "STRUCTURAL_DIRECTIVE", "TEMPLATE_REFERENCE", "TWO_WAY_BINDING"]}"#,
        ),
        VALID_ALPHABETICAL_TRUE_ORDER_2,
    );
}

const INVALID_ALPHABETICAL_TRUE_ORDER_2: &[&str] =
    &[r#"<div alpha="a" (gamma)="g()" beta="{{ b }}" [delta]="d"></div>"#];

#[test]
fn reports_alphabetical_true_order_2() {
    insta::assert_snapshot!(invalid(
        &only(
            "attributes-order",
            r#", {"alphabetical": true, "order": ["ATTRIBUTE_BINDING", "OUTPUT_BINDING", "INPUT_BINDING", "STRUCTURAL_DIRECTIVE", "TEMPLATE_REFERENCE", "TWO_WAY_BINDING"]}"#
        ),
        INVALID_ALPHABETICAL_TRUE_ORDER_2
    ));
}

const VALID_ALPHABETICAL_TRUE_CUSTOM_GROUPS_ORDER: &[&str] = &[
    r#"<button *ngIf="flag" neoAlignment="a" neoButton [neoSize]="s" neoThing="t" class="c" type="button" [color]="x" (click)="h()"></button>"#,
    r#"<button #neoValue neoValue="Save" i18n-neoValue></button>"#,
];

#[test]
fn accepts_alphabetical_true_custom_groups_order() {
    assert_valid(
        &only(
            "attributes-order",
            r#", {"alphabetical": true, "customGroups": [{"groupName": "neoAttr", "attributeNamePattern": "^neo"}], "order": ["STRUCTURAL_DIRECTIVE", "TEMPLATE_REFERENCE", "neoAttr", "ATTRIBUTE_BINDING", "INPUT_BINDING", "TWO_WAY_BINDING", "OUTPUT_BINDING"]}"#,
        ),
        VALID_ALPHABETICAL_TRUE_CUSTOM_GROUPS_ORDER,
    );
}

const INVALID_ALPHABETICAL_TRUE_CUSTOM_GROUPS_ORDER: &[&str] = &[
    r#"<button *ngIf="flag" class="c" neoAlignment="a" neoButton type="button" [color]="x" [neoSize]="s" (click)="h()"></button>"#,
    r#"<button neoValue="Save" i18n-neoValue #neoValue></button>"#,
];

#[test]
fn reports_alphabetical_true_custom_groups_order() {
    insta::assert_snapshot!(invalid(
        &only(
            "attributes-order",
            r#", {"alphabetical": true, "customGroups": [{"groupName": "neoAttr", "attributeNamePattern": "^neo"}], "order": ["STRUCTURAL_DIRECTIVE", "TEMPLATE_REFERENCE", "neoAttr", "ATTRIBUTE_BINDING", "INPUT_BINDING", "TWO_WAY_BINDING", "OUTPUT_BINDING"]}"#
        ),
        INVALID_ALPHABETICAL_TRUE_CUSTOM_GROUPS_ORDER
    ));
}

const VALID_ALPHABETICAL_FALSE_CUSTOM_GROUPS_ORDER: &[&str] = &[
    r#"<button neoButton [neoSize]="size" neoAlignment="start" type="button" (click)="save()"></button>"#,
];

#[test]
fn accepts_alphabetical_false_custom_groups_order() {
    assert_valid(
        &only(
            "attributes-order",
            r#", {"alphabetical": false, "customGroups": [{"groupName": "neoAttr", "attributeNamePattern": "^neo"}], "order": ["STRUCTURAL_DIRECTIVE", "TEMPLATE_REFERENCE", "neoAttr", "ATTRIBUTE_BINDING", "INPUT_BINDING", "TWO_WAY_BINDING", "OUTPUT_BINDING"]}"#,
        ),
        VALID_ALPHABETICAL_FALSE_CUSTOM_GROUPS_ORDER,
    );
}

const INVALID_ALPHABETICAL_FALSE_CUSTOM_GROUPS_ORDER: &[&str] =
    &[r#"<button class="primary" neoButton [neoSize]="size" neoAlignment="start"></button>"#];

#[test]
fn reports_alphabetical_false_custom_groups_order() {
    insta::assert_snapshot!(invalid(
        &only(
            "attributes-order",
            r#", {"alphabetical": false, "customGroups": [{"groupName": "neoAttr", "attributeNamePattern": "^neo"}], "order": ["STRUCTURAL_DIRECTIVE", "TEMPLATE_REFERENCE", "neoAttr", "ATTRIBUTE_BINDING", "INPUT_BINDING", "TWO_WAY_BINDING", "OUTPUT_BINDING"]}"#
        ),
        INVALID_ALPHABETICAL_FALSE_CUSTOM_GROUPS_ORDER
    ));
}

const VALID_ALPHABETICAL_FALSE_CUSTOM_GROUPS_ORDER_2: &[&str] = &[
    r#"<button
  #saveButton
  matButton="filled"
  [matBadge]="unsavedCount"
  matTooltip="Save changes"
  i18n-matTooltip
  [matTooltipDisabled]="saving"
  type="submit"
  [disabled]="saving"
  (click)="save()"
>
  Save
</button>"#,
    r#"<button matButton matTooltip="Save changes" i18n-matTooltip type="button"></button>"#,
];

#[test]
fn accepts_alphabetical_false_custom_groups_order_2() {
    assert_valid(
        &only(
            "attributes-order",
            r#", {"alphabetical": false, "customGroups": [{"groupName": "tooltip", "attributeNamePattern": "^matTooltip"}, {"groupName": "material", "attributeNamePattern": "^mat"}], "order": ["STRUCTURAL_DIRECTIVE", "TEMPLATE_REFERENCE", "material", "tooltip", "ATTRIBUTE_BINDING", "INPUT_BINDING", "TWO_WAY_BINDING", "OUTPUT_BINDING"]}"#,
        ),
        VALID_ALPHABETICAL_FALSE_CUSTOM_GROUPS_ORDER_2,
    );
}

const INVALID_ALPHABETICAL_FALSE_CUSTOM_GROUPS_ORDER_2: &[&str] = &[
    r#"<button type="button" matTooltip="Save changes" i18n-matTooltip></button>"#,
    r#"<button matTooltip="Save changes" matButton type="button"></button>"#,
];

#[test]
fn reports_alphabetical_false_custom_groups_order_2() {
    insta::assert_snapshot!(invalid(
        &only(
            "attributes-order",
            r#", {"alphabetical": false, "customGroups": [{"groupName": "tooltip", "attributeNamePattern": "^matTooltip"}, {"groupName": "material", "attributeNamePattern": "^mat"}], "order": ["STRUCTURAL_DIRECTIVE", "TEMPLATE_REFERENCE", "material", "tooltip", "ATTRIBUTE_BINDING", "INPUT_BINDING", "TWO_WAY_BINDING", "OUTPUT_BINDING"]}"#
        ),
        INVALID_ALPHABETICAL_FALSE_CUSTOM_GROUPS_ORDER_2
    ));
}

const VALID_ALPHABETICAL_TRUE_CUSTOM_GROUPS_ORDER_2: &[&str] =
    &[r#"<button matTooltip="Delete {{ name }}" i18n-matTooltip type="button"></button>"#];

#[test]
fn accepts_alphabetical_true_custom_groups_order_2() {
    assert_valid(
        &only(
            "attributes-order",
            r#", {"alphabetical": true, "customGroups": [{"groupName": "tooltip", "attributeNamePattern": "^matTooltip"}, {"groupName": "material", "attributeNamePattern": "^mat"}], "order": ["STRUCTURAL_DIRECTIVE", "TEMPLATE_REFERENCE", "material", "tooltip", "ATTRIBUTE_BINDING", "INPUT_BINDING", "TWO_WAY_BINDING", "OUTPUT_BINDING"]}"#,
        ),
        VALID_ALPHABETICAL_TRUE_CUSTOM_GROUPS_ORDER_2,
    );
}

const INVALID_ALPHABETICAL_TRUE_CUSTOM_GROUPS_ORDER_2: &[&str] =
    &[r#"<button matTooltip="Save changes" type="button" i18n-matTooltip></button>"#];

#[test]
fn reports_alphabetical_true_custom_groups_order_2() {
    insta::assert_snapshot!(invalid(
        &only(
            "attributes-order",
            r#", {"alphabetical": true, "customGroups": [{"groupName": "tooltip", "attributeNamePattern": "^matTooltip"}, {"groupName": "material", "attributeNamePattern": "^mat"}], "order": ["STRUCTURAL_DIRECTIVE", "TEMPLATE_REFERENCE", "material", "tooltip", "ATTRIBUTE_BINDING", "INPUT_BINDING", "TWO_WAY_BINDING", "OUTPUT_BINDING"]}"#
        ),
        INVALID_ALPHABETICAL_TRUE_CUSTOM_GROUPS_ORDER_2
    ));
}

const VALID_ALPHABETICAL_FALSE_CUSTOM_GROUPS_ORDER_3: &[&str] =
    &[r#"<button matTooltip="Save changes" matButton type="button"></button>"#];

#[test]
fn accepts_alphabetical_false_custom_groups_order_3() {
    assert_valid(
        &only(
            "attributes-order",
            r#", {"alphabetical": false, "customGroups": [{"groupName": "material", "attributeNamePattern": "^mat"}, {"groupName": "tooltip", "attributeNamePattern": "^matTooltip"}], "order": ["STRUCTURAL_DIRECTIVE", "TEMPLATE_REFERENCE", "material", "tooltip", "ATTRIBUTE_BINDING", "INPUT_BINDING", "TWO_WAY_BINDING", "OUTPUT_BINDING"]}"#,
        ),
        VALID_ALPHABETICAL_FALSE_CUSTOM_GROUPS_ORDER_3,
    );
}

const INVALID_ALPHABETICAL_TRUE: &[&str] = &[
    r#"<li><input type="text" id="input"></li>"#,
    r#"<div [disabled]="disabled" [class.disabled]="disabled"></div>"#,
    "<ng-template let-value #Template></ng-template>",
    r#"<ng-template let-value="something" let-anotherValue="else" #Template></ng-template>"#,
    r"<svg>
  <ng-template let-value #Template></ng-template>
</svg>",
    r#"<td mat-cell *matCellDef="let element"></td>"#,
    r#"<td mat-cell *matCellDef="
  let element
"></td>"#,
    r#"<div class="abc" *ngIf="sth.property as property "></div>"#,
    r#"<div title="abc" *structuralDirective abbr="abc"></div>"#,
    r#"<div i18n-alpha="a1" beta="b" alpha="a" i18n-beta="b1"></div>"#,
    r#"<div i18n="i" beta="b" alpha="a" pi="p">x</div>"#,
    r#"<div #alpha *ngIf="true" (epsilon)="e" beta="b" [gamma]="'g'" i18n-beta="b18" [(delta)]="d" pi="p"></div>"#,
    r#"<div [beta]="'b'" alpha="a" [gamma]="g" i18n-alpha="a18" i18n-beta="b18"></div>"#,
    r#"<ng-template i18n="@@a:b" let-foo #template>The value is {{ foo }}.</ng-template>"#,
];

#[test]
fn reports_alphabetical_true() {
    insta::assert_snapshot!(invalid(
        &only("attributes-order", r#", {"alphabetical": true}"#),
        INVALID_ALPHABETICAL_TRUE
    ));
}

const INVALID_ALPHABETICAL_FALSE_ORDER: &[&str] = &[r#"<input *ngIf="flag" class="className">"#];

#[test]
fn reports_alphabetical_false_order() {
    insta::assert_snapshot!(invalid(
        &only(
            "attributes-order",
            r#", {"alphabetical": false, "order": ["TEMPLATE_REFERENCE", "ATTRIBUTE_BINDING", "STRUCTURAL_DIRECTIVE", "INPUT_BINDING", "OUTPUT_BINDING", "TWO_WAY_BINDING"]}"#
        ),
        INVALID_ALPHABETICAL_FALSE_ORDER
    ));
}

const INVALID_ALPHABETICAL_TRUE_ORDER_3: &[&str] = &[
    r#"<input *ngIf="flag" [(ngModel)]="model" #inputRef id="input" class="className" [binding]="true" (output)="handleOutput($event)">"#,
];

#[test]
fn reports_alphabetical_true_order_3() {
    insta::assert_snapshot!(invalid(
        &only(
            "attributes-order",
            r#", {"alphabetical": true, "order": ["TEMPLATE_REFERENCE", "STRUCTURAL_DIRECTIVE", "ATTRIBUTE_BINDING", "INPUT_BINDING", "OUTPUT_BINDING", "TWO_WAY_BINDING"]}"#
        ),
        INVALID_ALPHABETICAL_TRUE_ORDER_3
    ));
}

const INVALID_ALPHABETICAL_TRUE_ORDER_4: &[&str] =
    &[r#"<div *structuralDirective class="abc"></div>"#];

#[test]
fn reports_alphabetical_true_order_4() {
    insta::assert_snapshot!(invalid(
        &only(
            "attributes-order",
            r#", {"alphabetical": true, "order": ["ATTRIBUTE_BINDING", "TEMPLATE_REFERENCE", "INPUT_BINDING", "OUTPUT_BINDING", "TWO_WAY_BINDING", "STRUCTURAL_DIRECTIVE"]}"#
        ),
        INVALID_ALPHABETICAL_TRUE_ORDER_4
    ));
}

const INVALID_ALPHABETICAL_FALSE_CUSTOM_GROUPS_ORDER_4: &[&str] =
    &[r#"<button type="button" (i18n-save)="save()"></button>"#];

#[test]
fn reports_alphabetical_false_custom_groups_order_4() {
    insta::assert_snapshot!(invalid(
        &only(
            "attributes-order",
            r#", {"alphabetical": false, "customGroups": [{"groupName": "i18nSave", "attributeNamePattern": "^i18n-save$"}], "order": ["i18nSave", "STRUCTURAL_DIRECTIVE", "TEMPLATE_REFERENCE", "ATTRIBUTE_BINDING", "INPUT_BINDING", "TWO_WAY_BINDING", "OUTPUT_BINDING"]}"#
        ),
        INVALID_ALPHABETICAL_FALSE_CUSTOM_GROUPS_ORDER_4
    ));
}

const INVALID_ALPHABETICAL_FALSE_CUSTOM_GROUPS_ORDER_5: &[&str] =
    &[r#"<button type="button" [title]="label" i18n-title></button>"#];

#[test]
fn reports_alphabetical_false_custom_groups_order_5() {
    insta::assert_snapshot!(invalid(
        &only(
            "attributes-order",
            r#", {"alphabetical": false, "customGroups": [{"groupName": "title", "attributeNamePattern": "^title$"}], "order": ["title", "STRUCTURAL_DIRECTIVE", "TEMPLATE_REFERENCE", "ATTRIBUTE_BINDING", "INPUT_BINDING", "TWO_WAY_BINDING", "OUTPUT_BINDING"]}"#
        ),
        INVALID_ALPHABETICAL_FALSE_CUSTOM_GROUPS_ORDER_5
    ));
}
