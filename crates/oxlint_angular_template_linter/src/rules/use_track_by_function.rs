use oxlint_angular_template_syntax::ast::{
    AngularAttribute, AngularTemplateBinding, AttributeKind, Element,
};

use super::{Options, bindings::bindings, known_options, names};
use crate::{Context, Rule};

const MESSAGE: &str = "Missing trackBy function in ngFor directive";
const HELP: &str = "Without it, a new array of the same items renders them all again";

/// `*ngFor` without `trackBy`.
#[derive(Debug)]
pub(crate) struct UseTrackByFunction {
    /// The inputs that give the function.
    inputs: Vec<String>,
}

impl UseTrackByFunction {
    pub(crate) fn new(options: &Options) -> Result<Self, String> {
        const OPTION: &str = "alias";
        known_options(options, &[OPTION])?;
        let mut inputs = names(options, OPTION)?;
        inputs.push("ngForTrackBy".to_owned());
        Ok(Self { inputs })
    }

    fn has_function<'n>(&self, mut names: impl Iterator<Item = &'n str>) -> bool {
        names.any(|name| self.inputs.iter().any(|input| input == name))
    }
}

impl Rule for UseTrackByFunction {
    fn is_local(&self) -> bool {
        true
    }

    fn check_element<'a>(&self, element: &Element<'a>, context: &mut Context<'_, 'a>) {
        let inputs = bindings(element, context).into_iter().filter(|it| it.role.is_input());
        let inputs = inputs.collect::<Vec<_>>();
        if let Some(list) = inputs.iter().find(|input| input.name == "ngForOf")
            && !self.has_function(inputs.iter().map(|input| input.name))
        {
            context.report(list.attribute.span(), MESSAGE, HELP);
        }
        for attribute in &element.attributes {
            let AttributeKind::Angular(kind @ AngularAttribute::Template(Some(bindings))) =
                &attribute.kind
            else {
                continue;
            };
            let directive = context.text(kind.target(attribute.name));
            let inputs = bindings.iter().filter_map(|binding| match binding {
                AngularTemplateBinding::Expression { key: Some(key), .. } => {
                    Some(directive_input(directive, context.text(*key)))
                }
                _ => None,
            });
            let inputs = inputs.collect::<Vec<_>>();
            if inputs.iter().any(|input| input == "ngForOf")
                && !self.has_function(inputs.iter().map(String::as_str))
            {
                context.report(attribute.span(), MESSAGE, HELP);
            }
        }
    }
}

/// `ngForTrackBy` for `trackBy` in `*ngFor`.
fn directive_input(directive: &str, key: &str) -> String {
    let mut letters = key.chars();
    let first = letters.next().into_iter().flat_map(char::to_uppercase);
    directive.chars().chain(first).chain(letters).collect()
}

#[cfg(test)]
#[path = "use_track_by_function_tests.rs"]
mod tests;
