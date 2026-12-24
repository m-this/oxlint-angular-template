use std::collections::HashMap;

use oxlint_angular_template_syntax::ast::Element;

use super::{
    Options,
    bindings::{Binding, Role, bindings, is_rendered},
    flag, known_options, names,
};
use crate::{Context, Rule};

/// `<p title="a" [title]="b">`, where one of the two does nothing.
#[derive(Debug)]
pub(crate) struct NoDuplicateAttributes {
    allows_two_way: bool,
    allows_style_precedence: bool,
    ignored: Vec<String>,
}

impl NoDuplicateAttributes {
    pub(crate) fn new(options: &Options) -> Result<Self, String> {
        const TWO_WAY: &str = "allowTwoWayDataBinding";
        const STYLE_PRECEDENCE: &str = "allowStylePrecedenceDuplicates";
        const IGNORE: &str = "ignore";
        known_options(options, &[TWO_WAY, STYLE_PRECEDENCE, IGNORE])?;
        Ok(Self {
            allows_two_way: flag(options, TWO_WAY, true)?,
            allows_style_precedence: flag(options, STYLE_PRECEDENCE, false)?,
            ignored: names(options, IGNORE)?,
        })
    }
}

/// What must be unique in an element.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Slot {
    Value,
    /// A `class` or a `style` that Angular merges with the binding of the same name.
    MergedText,
    Output,
}

impl Rule for NoDuplicateAttributes {
    fn is_local(&self) -> bool {
        true
    }

    fn check_element<'a>(&self, element: &Element<'a>, context: &mut Context<'_, 'a>) {
        if !is_rendered(element) {
            return;
        }
        let bindings = bindings(element, context);
        let is_style = |name: &str| matches!(name, "class" | "style");
        let merges = self.allows_style_precedence
            && bindings
                .iter()
                .any(|binding| binding.role.is_input() && is_style(&value_name(binding, context)));
        let mut slots = Vec::new();
        for binding in &bindings {
            if binding.role.has_value() {
                let name = value_name(binding, context);
                let slot = if merges && binding.role == Role::Text {
                    Slot::MergedText
                } else {
                    Slot::Value
                };
                slots.push((slot, name, binding.attribute.span()));
            }
            if binding.role == Role::Output {
                let name = context.text(binding.target).to_owned();
                slots.push((Slot::Output, name, binding.attribute.span()));
            }
            if binding.role == Role::TwoWay && !self.allows_two_way {
                slots.push((
                    Slot::Output,
                    format!("{}Change", binding.name),
                    binding.attribute.span(),
                ));
            }
        }
        let mut counts = HashMap::<_, usize>::new();
        for (slot, name, _) in &slots {
            *counts.entry((*slot, name.clone())).or_default() += 1;
        }
        for (slot, name, span) in slots {
            if self.ignored.contains(&name) {
                continue;
            }
            let message = format!("Duplicate attribute `{name}`");
            if counts.get(&(slot, name)).is_some_and(|&count| count > 1) {
                context.report(span, message, "Keep one of them, only one has an effect");
            }
        }
    }
}

/// `title` for `title`, `[title]` and `[attr.title]`, but `class.a` for `[class.a]`.
fn value_name(binding: &Binding<'_, '_>, context: &Context<'_, '_>) -> String {
    context.text(binding.target).replacen("attr.", "", 1)
}

#[cfg(test)]
#[path = "no_duplicate_attributes_tests.rs"]
mod tests;
