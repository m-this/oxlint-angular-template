use oxlint_angular_template_syntax::ast::{AngularAttribute, AttributeKind, Element};

use super::{Options, expressions::string_value, known_options, names};
use crate::{Context, Rule};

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
            if context.template.attribute_code(attribute).and_then(string_value).is_some() {
                context.report(
                    attribute.span(),
                    "Using a property is more efficient than binding a static string.",
                    "Write it as a plain attribute, without the brackets and the inner quotes",
                );
            }
        }
    }
}
