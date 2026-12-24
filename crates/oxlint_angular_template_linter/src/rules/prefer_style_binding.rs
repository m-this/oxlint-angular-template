use oxc_ast::ast::{Expression, TemplateElement};
use oxc_span::GetSpan;
use oxlint_angular_template_syntax::ast::{AngularAttribute, AttributeKind, Element};

use super::{
    Options,
    bindings::{Binding, Role, bindings},
    flag, known_options,
};
use crate::{Context, Rule};

/// In lowercase.
#[rustfmt::skip]
const UNITS: [&str; 51] = [
    "px", "em", "rem", "%", "vh", "vw", "vmin", "vmax", "cm", "mm", "in", "pt", "pc", "ex", "ch",
    "fr", "deg", "rad", "grad", "turn", "s", "ms", "hz", "khz", "dpi", "dpcm", "dppx", "cap", "ic",
    "lh", "rlh", "vi", "vb", "svw", "svh", "lvw", "lvh", "dvw", "dvh", "cqw", "cqh", "cqi", "cqb",
    "cqmin", "cqmax", "svmin", "svmax", "lvmin", "lvmax", "dvmin", "dvmax",
];

/// `[ngStyle]`, where `[style]` does the same without a directive.
#[derive(Debug)]
pub(crate) struct PreferStyleBinding {
    /// Reports `[style.width]="'3px'"` too, for `[style.width.px]="3"`.
    binds_units: bool,
}

impl PreferStyleBinding {
    pub(crate) fn new(options: &Options) -> Result<Self, String> {
        const OPTION: &str = "bindUnits";
        known_options(options, &[OPTION])?;
        Ok(Self { binds_units: flag(options, OPTION, false)? })
    }
}

impl Rule for PreferStyleBinding {
    fn is_local(&self) -> bool {
        true
    }

    fn check_element<'a>(&self, element: &Element<'a>, context: &mut Context<'_, 'a>) {
        for binding in bindings(element, context) {
            if binding.role.is_input() && binding.name == "ngStyle" {
                context.report(
                    binding.attribute.span(),
                    "Consider using [style] or [style.property] bindings instead of [ngStyle] where applicable.",
                    "Keep `[ngStyle]` for an object that is changed in place",
                );
            }
            if self.binds_units
                && binding.role == Role::Style
                && let Some(property) = context.text(binding.target).strip_prefix("style.")
                && !property.contains('.')
                && let Some(unit) = embedded_unit(&binding, context)
            {
                context.report(
                    binding.attribute.span(),
                    format!("Consider using [style.{property}.{unit}] instead of embedding the unit in the bound value."),
                    "With the unit in its name, a binding removes the style for `null`, `undefined` and `''`",
                );
            }
        }
    }
}

fn embedded_unit(binding: &Binding<'_, '_>, context: &Context<'_, '_>) -> Option<String> {
    let value = binding.attribute.value?.span;
    if let AttributeKind::Angular(AngularAttribute::Interpolation(interpolations)) =
        &binding.attribute.kind
    {
        let [interpolation] = interpolations.as_slice() else { return None };
        let after =
            context.text(value).get((interpolation.expression.end + 2 - value.start) as usize..)?;
        let is_first = interpolation.expression.start == value.start + 2;
        return is_first.then(|| unit(after)).flatten();
    }
    let code = context.template.first_code(value)?;
    let expression = code.expression();
    let inner = match expression {
        Expression::ParenthesizedExpression(parentheses) => &parentheses.expression,
        expression => expression,
    };
    match inner {
        Expression::StringLiteral(literal) if code.pipelines.is_empty() => {
            unit(after_number(literal.value.as_str()?)?)
        }
        Expression::TemplateLiteral(template)
            // A pipe in `${}` does not matter, one on the whole does
            if !code.pipelines.iter().any(|it| {
                it.operand == code.source_span(template.span)
                    || it.operand == code.source_span(expression.span())
            }) =>
        {
            match template.quasis.as_slice() {
                [first, last] if text(first)?.is_empty() => unit(text(last)?),
                _ => None,
            }
        }
        _ => None,
    }
}

fn text<'e>(element: &'e TemplateElement<'_>) -> Option<&'e str> {
    element.value.cooked.as_ref().and_then(|text| text.as_str())
}

fn unit(text: &str) -> Option<String> {
    let unit = text.to_ascii_lowercase();
    UNITS.contains(&unit.as_str()).then_some(unit)
}

/// What follows `-1.5` in `-1.5px`.
fn after_number(text: &str) -> Option<&str> {
    let digits =
        |text: &str| text.len() - text.trim_start_matches(|it: char| it.is_ascii_digit()).len();
    let unsigned = text.strip_prefix(['+', '-']).unwrap_or(text);
    let whole = digits(unsigned);
    let rest = unsigned.get(whole..)?;
    if let Some(decimals) = rest.strip_prefix('.') {
        let count = digits(decimals);
        return if count > 0 { decimals.get(count..) } else { None };
    }
    (whole > 0).then_some(rest)
}

#[cfg(test)]
#[path = "prefer_style_binding_tests.rs"]
mod tests;
