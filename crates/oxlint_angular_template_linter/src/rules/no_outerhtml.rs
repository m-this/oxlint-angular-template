use oxlint_angular_template_syntax::ast::Element;

use super::bindings::{bindings, is_dom_element};
use crate::{Context, Rule};

/// `[outerHTML]`, which replaces the element Angular has to update.
#[derive(Debug)]
pub(crate) struct NoOuterhtml;

impl Rule for NoOuterhtml {
    fn is_local(&self) -> bool {
        true
    }

    fn check_element<'a>(&self, element: &Element<'a>, context: &mut Context<'_, 'a>) {
        if !is_dom_element(element) {
            return;
        }
        for binding in bindings(element, context) {
            if binding.role.has_value() && binding.name.eq_ignore_ascii_case("outerhtml") {
                context.report(
                    binding.target,
                    "Do not use `outerHTML`. Binding to `[outerHTML]` throws on update because setting `outerHTML` replaces the host element itself, so Angular loses its reference to the node (\"This element has no parent node\"); a static `outerHTML` attribute is not a real DOM attribute and has no effect. Use `[innerHTML]` (being mindful of sanitization) or restructure the template instead.",
                    "`[innerHTML]` changes what is in the element and keeps the element",
                );
            }
        }
    }
}

#[cfg(test)]
#[path = "no_outerhtml_tests.rs"]
mod tests;
