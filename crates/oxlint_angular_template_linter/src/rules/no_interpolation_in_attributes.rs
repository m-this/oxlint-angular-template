use oxlint_angular_template_syntax::ast::{AngularAttribute, Attribute, AttributeKind, Element};
use serde_json::Value;

use super::{Options, known_options};
use crate::{Context, Fix, Rule};

/// `title="{{ a }}"`, which turns the value into a string where `[title]="a"` does not.
#[derive(Debug)]
pub(crate) struct NoInterpolationInAttributes {
    allow_substring: bool,
}

impl NoInterpolationInAttributes {
    pub(crate) fn new(options: &Options) -> Result<Self, String> {
        const OPTION: &str = "allowSubstringInterpolation";
        known_options(options, &[OPTION])?;
        match options.get(OPTION) {
            None => Ok(Self { allow_substring: false }),
            Some(Value::Bool(allow)) => Ok(Self { allow_substring: *allow }),
            Some(_) => Err(format!("\"{OPTION}\" must be true or false")),
        }
    }
}

impl Rule for NoInterpolationInAttributes {
    fn is_local(&self) -> bool {
        true
    }

    fn check_element<'a>(&self, element: &Element<'a>, context: &mut Context<'_, 'a>) {
        for attribute in &element.attributes {
            let AttributeKind::Angular(AngularAttribute::Interpolation(interpolations)) =
                &attribute.kind
            else {
                continue;
            };
            let Some(value) = attribute.value.map(|value| value.span) else { continue };
            // What the expressions and their `{{ }}` do not cover is text
            let interpolated =
                interpolations.iter().map(|it| it.expression.end - it.expression.start + 4);
            let has_text = interpolated.sum::<u32>() < value.end - value.start;
            if self.allow_substring && has_text {
                continue;
            }
            let is_one_expression = !has_text && interpolations.len() == 1;
            let fix = is_one_expression.then(|| binding(element, attribute, context)).flatten();
            context.report_fix(
                value,
                "Use property binding [attribute]=\"value\" instead of interpolation {{ value }} for an attribute.",
                "An interpolation always gives a string, a property binding keeps the value as it is",
                fix,
            );
        }
    }
}

/// `name="{{ a }}"` as `[name]="a"`.
fn binding<'a>(
    element: &Element<'a>,
    attribute: &Attribute<'a>,
    context: &Context<'_, 'a>,
) -> Option<Fix> {
    let name = context.text(attribute.name);
    // The fix would drop what `i18n-name` asks to translate
    let translation = format!("i18n-{name}");
    if name.starts_with('[')
        || name.starts_with("bind-")
        || element.attributes.iter().any(|it| context.text(it.name) == translation)
    {
        return None;
    }
    let value = context.text(attribute.value?.span);
    let expression = value.strip_prefix("{{")?.strip_suffix("}}")?.trim();
    // Angular does not decode character references the same way in both
    if expression.is_empty() || value.contains('&') {
        return None;
    }
    let quote = if expression.contains('"') { '\'' } else { '"' };
    Some(Fix::replace(attribute.span(), format!("[{name}]={quote}{expression}{quote}")))
}
