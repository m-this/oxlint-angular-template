use oxlint_angular_template_syntax::ast::{AngularAttribute, AttributeKind, Element};

use crate::{Context, Fix, Rule};

/// `([x])="y"`, a typo of the two-way binding `[(x)]="y"`.
#[derive(Debug)]
pub(crate) struct BananaInBox;

impl Rule for BananaInBox {
    fn is_local(&self) -> bool {
        true
    }

    fn check_element<'a>(&self, element: &Element<'a>, context: &mut Context<'_, 'a>) {
        for attribute in &element.attributes {
            let AttributeKind::Angular(kind @ AngularAttribute::Event(..)) = &attribute.kind else {
                continue;
            };
            let event = context.text(kind.target(attribute.name));
            if event.find('[').is_some_and(|open| event.rfind(']').is_some_and(|at| at > open)) {
                // Anything around the brackets would be lost, so there is no fix then
                let inner = event.strip_prefix('[').and_then(|it| it.strip_suffix(']'));
                let fix = inner
                    .filter(|_| context.text(attribute.name) == format!("({event})"))
                    .map(|inner| Fix::replace(attribute.name, format!("[({inner})]")));
                context.report_fix(
                    attribute.span(),
                    "Invalid binding syntax. Use [(expr)] instead",
                    "Write the parentheses inside the brackets",
                    fix,
                );
            }
        }
    }
}
