//! The cases of angular-eslint 22.9.0.

use super::super::tests::{assert_valid, invalid, only};

const VALID_DEFAULT: &[&str] = &[
    "{{ `prefix-${value}-suffix` }}",
    "{{ 42 + 42 }}",
    "{{ value + value2 }}",
    "{{ value() + value2() }}",
    "{{ 'simple-quote' | pipe }}",
    r#"{{ "double-quote" }}""#,
    "{{ `backquote` }}",
    "@if (`prefix-${value}-suffix`) {}",
    "@defer (when `prefix-${value}-suffix`) {}",
    "@let letValue = `prefix-${value}-suffix`;",
    "<h1>{{ `prefix-${value}-suffix` }}</h1>",
    r#"<my-component class="prefix-{{value}}-suffix"></my-component>"#,
    r#"<my-component [class]="`prefix-${value}-suffix`"></my-component>"#,
    r#"<my-component *directive="`prefix-${value}-suffix` | pipe" />"#,
];

#[test]
fn accepts_default() {
    assert_valid(&only("prefer-template-literal", ""), VALID_DEFAULT);
}

const INVALID_DEFAULT: &[&str] = &[
    r#"<div [style.--row-height]="itemSize() + 'px'">Example</div>"#,
    r"{{
'a'
 +
'b'
}}",
    r#"{{ 'pre"fix-' + '-suf\'fix' }}"#,
    r#"{{ "pre'fix-" + "-suf\"fix" }}"#,
    "{{ `prefix-${value}-suffix` + `-prefix2-${value2}-suffix2` }}",
    r#"{{ `prefix-${a}-${b + '-special\'"\`-char'}-${d}-suffix` }}"#,
    "{{ `prefix-${a}-${b + `-inside-${c}`}-${d}-suffix` }}",
    "{{ `prefix-${a}-${'b' + 'c'}-${d}-suffix` }}",
    r#"{{ 'pre"fix-' + "-suf'fix" }}"#,
    r#"{{ 'pre`fix-' + `'pre\`fix"-${value}-"suf\`fix'` }}"#,
    r#"{{ "pre'fix-" + '-suf"fix' }}"#,
    r#"{{ "pre`fix-" + `'pre\`fix"-${value}-"suf\`fix'` }}"#,
    r#"<my-component [class]="'prefix-' + myClass | pipe"></my-component>"#,
    r#"@if (value() + "-suffix" | pipe) {}"#,
    "@defer (when value() + '-suffix' | pipe) {}",
    "@let letValue = value() + '-suffix';",
    "{{ 'prefix-' + 42 }}",
    "{{ 'prefix-' + null }}",
    "{{ 'prefix-' + undefined }}",
    "{{ 'prefix-' + true }}",
    "{{ 'prefix-' + value }}",
    "{{ 'prefix-' + value() }}",
    "{{ 'prefix-' + [42] }}",
    "{{ 'prefix-' + (condition ? 'true' : 'false') }}",
    "{{ 'prefix-' + ('value' | pipe) }}",
    r#"{{ "prefix-" + 42 }}"#,
    r#"{{ "prefix-" + null }}"#,
    r#"{{ "prefix-" + undefined }}"#,
    r#"{{ "prefix-" + true }}"#,
    r#"{{ "prefix-" + value }}"#,
    r#"{{ "prefix-" + value() }}"#,
    r#"{{ "prefix-" + [42] }}"#,
    "{{ `prefix-${value}-suffix` + 42 }}",
    "{{ `prefix-${value}-suffix` + null }}",
    "{{ `prefix-${value}-suffix` + undefined }}",
    "{{ `prefix-${value}-suffix` + false }}",
    "{{ `prefix-${value}-suffix` + value2 }}",
    "{{ `prefix-${value}-suffix` + value2() }}",
    "{{ `prefix-${value}-suffix` + [42] }}",
    "{{ `prefix-${value}-suffix` + (condition ? 'true' : 'false') }}",
    "{{ `prefix-${value}-suffix` + ('value' | pipe) }}",
    "{{ 42 + '-suffix' }}",
    "{{ null + '-suffix' }}",
    "{{ undefined + '-suffix' }}",
    "{{ true + '-suffix' }}",
    "{{ value + '-suffix' }}",
    "{{ value() + '-suffix' }}",
    "{{ [42] + '-suffix' }}",
    r#"{{ `'pre\`fix"-${value}-"suf\`fix'` + '-suf`fix' }}"#,
    "{{ (condition ? 'true' : 'false') + '-suffix' }}",
    "{{ (value + 1) + '-suffix' }}",
    "{{ ('value' | pipe) + '-suffix' }}",
    r#"{{ 42 + "-suffix" }}"#,
    r#"{{ null + "-suffix" }}"#,
    r#"{{ undefined + "-suffix" }}"#,
    r#"{{ true + "-suffix" }}"#,
    r#"{{ value + "-suffix" }}"#,
    r#"{{ value() + "-suffix" }}"#,
    r#"{{ [42] + "-suffix" }}"#,
    r#"{{ `'pre\`fix"-${value}-"suf\`fix'` + "-suf`fix" }}"#,
    r#"{{ (condition ? 'true' : 'false') + "-suffix" }}"#,
    r#"{{ ('value' | pipe) + "-suffix" }}"#,
    "{{ 42 + `prefix-${value}-suffix` }}",
    "{{ null + `prefix-${value}-suffix` }}",
    "{{ undefined + `prefix-${value}-suffix` }}",
    "{{ false + `prefix-${value}-suffix` }}",
    "{{ value2 + `prefix-${value}-suffix` }}",
    "{{ value2() + `prefix-${value}-suffix` }}",
    "{{ [42] + `prefix-${value}-suffix` }}",
    "{{ (condition ? 'true' : 'false') + `prefix-${value}-suffix` }}",
    "{{ ('value' | pipe) + `prefix-${value}-suffix` }}",
    r#"<ng-container
    *ngTemplateOutlet="selector;
        context: {
            name: 'test-' + item.id,
            value: 42
        }
    "
/>
<div></div>"#,
    r#"<div [ngStyle]="{
    width: 10 + 'px'
}"></div>"#,
    r#"<div [ngStyle]="
     { width: 10 + 'px' }
"></div>"#,
    r#"<ng-container
    *ngTemplateOutlet="
      selector;
        context: {
            name: 'test-' + item.id,
            value: 42
        }
    "
/>
<div></div>"#,
    r#"<div [class]="
     'a' + 'b'
"></div>"#,
    "{{ 'a' + 'b' + 'c' }}",
    "{{ x.type + '' + y }}",
    "{{ x.type + '' + $any(x).label + '' + $any(x).to }}",
    "{{ 'a' + 'b' + 'c' + 'd' }}",
    "{{ 'prefix-' + value + '-middle-' + value2 + '-suffix' }}",
    "{{ getValue() + '-' + getOther() + '-end' }}",
    r"{{ '\\' + name }}",
    r"{{ 'C:\\new\\' + name }}",
    r"{{ 'a\\' + 'b' }}",
    "{{ 'cost: $' + '{' + n + '}' }}",
    "{{ `a$${'{b}' + x}` }}",
    "{{ `${x + '$'}{b}` }}",
    "{{ `$${'{' + 'b}'}` }}",
    "{{ `a$${'{' + x}` }}",
    r"{{ `a$\{b}` + x }}",
    "{{ `a$${'' + ''}{b}` }}",
    r"{{ `${'\r' + x}` }}",
];

#[test]
fn reports_default() {
    insta::assert_snapshot!(invalid(&only("prefer-template-literal", ""), INVALID_DEFAULT));
}
