use oxlint_angular_template_syntax::ast::Element;

use super::{
    aria_tables::{PROPERTIES, Property, ValueType},
    elements::{self, Binding, Value},
};
use crate::{Context, Rule};

/// An ARIA attribute that does not exist, or a value it does not take.
#[derive(Debug)]
pub(crate) struct ValidAria;

fn property(name: &str) -> Option<&'static Property> {
    PROPERTIES.iter().find(|property| property.name == name)
}

impl Rule for ValidAria {
    fn is_local(&self) -> bool {
        true
    }

    fn check_element<'a>(&self, element: &Element<'a>, context: &mut Context<'_, 'a>) {
        if !elements::is_counted(element) {
            return;
        }
        for binding in elements::bindings(element, context) {
            check_camel_case(&binding, context);
            check_hyphenated(element, &binding, context);
        }
    }
}

/// `[attr.ariaLabel]`, which sets an attribute of that very name.
fn check_camel_case(binding: &Binding<'_, '_>, context: &mut Context<'_, '_>) {
    let name = binding.name;
    let Some(rest) = name.strip_prefix("aria") else { return };
    if !binding.is_attr || !rest.starts_with(|first: char| first.is_ascii_uppercase()) {
        return;
    }
    let suggested = format!("aria-{}", rest.to_lowercase());
    if property(&suggested).is_none() {
        report_unknown(binding, context);
        return;
    }
    let message = format!(
        "`attr.{name}` sets a literal attribute named `{name}`; use the hyphenated `attr.{suggested}` instead"
    );
    context.report(binding.attribute.span(), message, "Write the attribute's own name");
}

fn check_hyphenated<'a>(
    element: &Element<'a>,
    binding: &Binding<'_, 'a>,
    context: &mut Context<'_, 'a>,
) {
    let name = binding.name;
    let lower = name.to_ascii_lowercase();
    let is_aria = lower.strip_prefix("aria-").is_some_and(|rest| !rest.is_empty());
    // Only `attr.` bindings are matched whatever their case
    if !is_aria
        || !(name.starts_with("aria-") || binding.is_attr)
        || !elements::dom_name(element, context).is_some_and(|tag| {
            elements::is_dom_element(tag)
                || (!tag.bytes().any(|byte| byte.is_ascii_lowercase())
                    && elements::is_dom_element(&tag.to_ascii_lowercase()))
        })
    {
        return;
    }
    let Some(property) = property(&lower) else {
        report_unknown(binding, context);
        return;
    };
    if !is_valid(property, &elements::value(binding, context)) {
        let message = format!(
            "The `{name}` has an invalid value. Check the valid values at https://raw.githack.com/w3c/aria/stable/#roles"
        );
        context.report(binding.attribute.span(), message, "Use a value the attribute takes");
    }
}

fn report_unknown(binding: &Binding<'_, '_>, context: &mut Context<'_, '_>) {
    let message = format!("The `{}` is an invalid ARIA attribute", binding.name);
    context.report(binding.attribute.span(), message, "Remove it, or check its spelling");
}

fn is_valid(property: &Property, value: &Value<'_>) -> bool {
    let is_nil = matches!(value, Value::Null | Value::Undefined | Value::Array | Value::Object(_));
    if *value == Value::Dynamic || (property.allows_undefined && is_nil) {
        return true;
    }
    let is_boolean = matches!(value, Value::Boolean(_) | Value::Text("true" | "false"));
    let has_token = |token: &str| property.values.contains(&token);
    match property.kind {
        ValueType::Boolean => is_boolean,
        ValueType::Tristate => is_boolean || is_nil || *value == Value::Text("mixed"),
        ValueType::Id | ValueType::IdList => true,
        ValueType::Integer => is_integer(value),
        ValueType::Number => match value {
            Value::Number(number) => number.is_finite(),
            Value::Text(text) => {
                text.trim_start().starts_with(|first: char| {
                    first.is_ascii_digit() || matches!(first, '+' | '-' | '.')
                }) && number(text).is_some()
            }
            _ => false,
        },
        ValueType::String => matches!(value, Value::Text(_)),
        ValueType::Token => match value {
            Value::Boolean(boolean) => has_token(if *boolean { "true" } else { "false" }),
            Value::Text(token) => has_token(token),
            _ => false,
        },
        ValueType::TokenList => matches!(
            value,
            Value::Text(tokens) if !tokens.trim().is_empty() && tokens.split_whitespace().all(has_token)
        ),
    }
}

fn is_integer(value: &Value<'_>) -> bool {
    match value {
        Value::Number(number) => number.is_finite() && number.fract() == 0.0,
        Value::Text(text) => {
            let digits = text.trim_start();
            let digits = digits.strip_prefix(['+', '-']).unwrap_or(digits);
            digits.starts_with(|first: char| first.is_ascii_digit())
                && number(text).is_some_and(|number| number.fract() == 0.0)
        }
        _ => false,
    }
}

/// The finite number JavaScript's `Number(text)` gives, for text that is not blank.
fn number(text: &str) -> Option<f64> {
    let text = text.trim();
    let radix = match text.get(..2) {
        Some("0x" | "0X") => Some(16),
        Some("0o" | "0O") => Some(8),
        Some("0b" | "0B") => Some(2),
        _ => None,
    };
    let number = match radix {
        Some(radix) => f64::from(u32::from_str_radix(text.get(2..)?, radix).ok()?),
        None => text.parse().ok()?,
    };
    number.is_finite().then_some(number)
}

#[cfg(test)]
mod tests {
    // The valid and invalid cases of angular-eslint 22.9.0
    use crate::rules::tests::{assert_valid, invalid, only};

    #[test]
    fn accepts() {
        assert_valid(
            &only("valid-aria", ""),
            &[
                r#"<input aria-labelledby="Text">"#,
                r#"<div ariaselected="0"></div>"#,
                r#"<textarea [attr.aria-readonly]="readonly"></textarea>"#,
                r#"<button [variant]="variant">Text</button>"#,
                r#"<div aria-expanded="true">aria-expanded</div>"#,
                r#"<div aria-haspopup="menu">aria-haspopup</div>"#,
                r#"<div [attr.aria-pressed]="undefined">aria-pressed</div>"#,
                r#"<input [attr.aria-rowcount]="2">"#,
                r#"<table aria-rowcount="-1"></table>"#,
                r#"<div aria-relevant="additions">additions</div>"#,
                r#"<div aria-relevant="additions removals">additions removals</div>"#,
                r#"<div aria-relevant="additions text">the ARIA default value</div>"#,
                r#"<div aria-relevant="  additions   text  ">surrounding and repeated whitespace</div>"#,
                r#"<div aria-dropeffect="copy move">copy move</div>"#,
                r#"<div aria-checked="false">checked</div>"#,
                r#"<div role="slider" [attr.aria-valuemin]="1"></div>"#,
                r#"<div role="slider" aria-valuemin="1"></div>"#,
                r#"<div aria-="text">Text</div>"#,
                r#"
      <input
        aria-placeholder="Placeholder"
        aria-orientation="undefined"
        [attr.aria-checked]="test && isChecked"
        [attr.aria-hidden]="'abc' | appAria"
        [attr.aria-invalid]="hasError ? 'grammar' : 'spelling'"
        [attr.aria-label]="inputSchema!.label"
        [attr.aria-live]="inputSchema['live']"
        [attr.aria-required]="inputSchema?.isRequired">
    "#,
                r#"<app-custom aria-x="text">Text</app-custom>"#,
                r#"<app-test aria-expanded="notABoolean"></app-test>"#,
                r#"<div aria-checked="mixed">checked</div>"#,
                r#"<div aria-pressed="mixed">checked</div>"#,
                r#"<div [ariaLabel]="x"></div>"#,
                r#"<app-foo [ariaLabel]="x"></app-foo>"#,
                r#"<div attr.aria-label="{{x}}"></div>"#,
                r#"<div attr.aria-label="Close"></div>"#,
                r#"<div aria-Label="Close"></div>"#,
                r#"<div [attr.aria-Label]="label"></div>"#,
            ],
        );
    }

    #[test]
    fn reports() {
        insta::assert_snapshot!(invalid(
            &only("valid-aria", ""),
            &[
                r#"
        <div aria-roledescriptio="text">Text</div>
        <input [aria-labelby]="label">
        <input [attr.aria-requiredIf]="required">
      "#,
                r#"
        <INPUT [aria-labelby]="label">
      "#,
                r#"
        <div aria-expanded="notABoolean">notABoolean</div>
        <div aria-haspopup="notAToken">notAToken</div>
        <input [attr.aria-rowcount]="{ a: 2 }">notAnInteger
        <div aria-relevant="notATokenList">notATokenList</div>
        <div aria-checked="notATristate">notATristate</div>
        <div role="slider" [attr.aria-valuemin]="[1, 2]">notANumber</div>
        <input [attr.aria-placeholder]="4">notAPlaceholder
               @@@@@@@@@@@@@@@@@@@@@@@@@@@
      "#,
                r#"
        <div aria-relevant="additions notAToken">Text</div>
        <div aria-dropeffect="copy notAToken">Text</div>
        <div aria-relevant="   ">Text</div>
      "#,
                r#"
        <div [attr.ariaLabel]="label"></div>
      "#,
                r#"
        <app-foo [attr.ariaLabel]="x"></app-foo>
      "#,
                r#"
        <div [attr.ariaDescribedBy]="x"></div>
      "#,
                r#"
        <div [attr.ariaLabelby]="x"></div>
      "#,
                r#"
        <div [attr.aria-labelby]="x"></div>
      "#,
                r#"
        <div [attr.ARIA-labelx]="x"></div>
      "#,
                r#"
        <div aria-Hidden="notABoolean"></div>
      "#,
            ],
        ));
    }
}
