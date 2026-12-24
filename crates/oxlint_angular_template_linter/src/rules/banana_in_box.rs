use oxlint_angular_template_syntax::ast::{AngularAttribute, AttributeKind, Element};

use crate::{Context, Rule};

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
                context.report(
                    attribute.span(),
                    "Invalid binding syntax. Use [(expr)] instead",
                    "Write the parentheses inside the brackets",
                );
            }
        }
    }
}
