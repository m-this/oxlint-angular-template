use oxlint_angular_template_syntax::ast::{AngularAttribute, Attribute, AttributeKind, Element};

use super::{Options, expressions::string_value, known_options, names};
use crate::{Context, Fix, Rule};

/// Properties that do not do what the attribute of the same name does.
const PROPERTIES_ONLY: [&str; 5] =
    ["innerHTML", "innerHtml", "innerText", "outerHTML", "textContent"];

/// `[title]="'a'"`, a binding for a value that never changes.
#[derive(Debug)]
pub(crate) struct PreferStaticStringProperties {
    ignored: Vec<String>,
}

impl PreferStaticStringProperties {
    pub(crate) fn new(options: &Options) -> Result<Self, String> {
        const OPTION: &str = "ignore";
        known_options(options, &[OPTION])?;
        Ok(Self { ignored: names(options, OPTION)? })
    }
}

impl Rule for PreferStaticStringProperties {
    fn is_local(&self) -> bool {
        true
    }

    fn check_element<'a>(&self, element: &Element<'a>, context: &mut Context<'_, 'a>) {
        for attribute in &element.attributes {
            let AttributeKind::Angular(kind @ AngularAttribute::Property(..)) = &attribute.kind
            else {
                continue;
            };
            let name = context.text(kind.target(attribute.name));
            // `[@animation]`, `[class.a]`, `[style.a]` and `[attr.a]` have no plain form
            if name.contains(['@', '.'])
                || PROPERTIES_ONLY.contains(&name)
                || self.ignored.iter().any(|ignored| ignored == name)
            {
                continue;
            }
            if let Some(literal) = context.template.attribute_code(attribute).and_then(string_value)
            {
                let fix = plain(attribute, name, literal, context);
                context.report_fix(
                    attribute.span(),
                    "Using a property is more efficient than binding a static string.",
                    "Write it as a plain attribute, without the brackets and the inner quotes",
                    fix,
                );
            }
        }
    }
}

/// `[name]="'literal'"` as `name="literal"`.
fn plain<'a>(
    attribute: &Attribute<'a>,
    name: &str,
    literal: &str,
    context: &Context<'_, 'a>,
) -> Option<Fix> {
    // A plain attribute would read them as an interpolation
    if literal.contains("{{") {
        return None;
    }
    let is_double = context.text(attribute.value?.span).trim_start().starts_with('"');
    let (quote, entity) = if is_double { ('\'', "&#39;") } else { ('"', "&quot;") };
    let literal = literal.replace('&', "&amp;").replace(quote, entity);
    Some(Fix::replace(attribute.span(), format!("{name}={quote}{literal}{quote}")))
}
