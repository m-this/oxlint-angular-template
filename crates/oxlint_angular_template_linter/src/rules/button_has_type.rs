use oxlint_angular_template_syntax::ast::{AngularAttribute, Attribute, AttributeKind, Element};

use super::{Options, expressions::string_value, known_options, names};
use crate::{Context, Rule};

const VALID_TYPES: [&str; 3] = ["button", "submit", "reset"];
const HELP: &str =
    "Set it to `button`, `submit` or `reset`: a button without a type submits its form";

/// A `<button>` without a `type`, or with one HTML does not know.
#[derive(Debug)]
pub(crate) struct ButtonHasType {
    /// Attributes and inputs that excuse a missing type, for directives that set it.
    ignored_directives: Vec<String>,
}

impl ButtonHasType {
    pub(crate) fn new(options: &Options) -> Result<Self, String> {
        const OPTION: &str = "ignoreWithDirectives";
        known_options(options, &[OPTION])?;
        let ignored_directives = names(options, OPTION)?;
        if let Some(name) = ignored_directives.iter().find(|name| name.starts_with('/')) {
            return Err(format!("\"{OPTION}\" does not support regular expressions yet: {name}"));
        }
        Ok(Self { ignored_directives })
    }
}

impl Rule for ButtonHasType {
    fn is_local(&self) -> bool {
        true
    }

    fn check_element<'a>(&self, element: &Element<'a>, context: &mut Context<'_, 'a>) {
        if element.key != "button" {
            return;
        }
        let names = element
            .attributes
            .iter()
            .filter_map(|attribute| Some((attribute, input_name(attribute, context)?)));
        let names = names.collect::<Vec<_>>();
        let types = names.iter().filter(|(_, name)| *name == "type");
        let types = types.map(|(attribute, _)| *attribute).collect::<Vec<_>>();
        if types.is_empty()
            && !names.iter().any(|(_, name)| self.ignored_directives.iter().any(|it| it == name))
        {
            context.report(element.start_tag, "Type for <button> is missing", HELP);
        }
        for attribute in types {
            if let Some(value) = static_value(attribute, context)
                && !VALID_TYPES.contains(&value.as_str())
            {
                let message = format!("\"{value}\" can not be used as a type for <button>");
                context.report(attribute.span(), message, HELP);
            }
        }
    }
}

/// The name of an attribute or an input: `type` for `type`, `[type]` and `[attr.type]`.
fn input_name<'a>(attribute: &Attribute<'a>, context: &Context<'_, 'a>) -> Option<&'a str> {
    match &attribute.kind {
        AttributeKind::Plain => Some(context.text(attribute.name)),
        AttributeKind::Angular(
            kind @ (AngularAttribute::Property(..)
            | AngularAttribute::TwoWay(..)
            | AngularAttribute::Interpolation(_)),
        ) => {
            let name = context.text(kind.target(attribute.name));
            Some(name.strip_prefix("attr.").unwrap_or(name))
        }
        _ => None,
    }
}

/// The value when the template alone tells it: a plain attribute's, or a string literal's.
fn static_value<'a>(attribute: &Attribute<'a>, context: &Context<'_, 'a>) -> Option<String> {
    match &attribute.kind {
        AttributeKind::Plain => {
            Some(attribute.value.map_or("", |value| context.text(value.span)).to_owned())
        }
        AttributeKind::Angular(AngularAttribute::Property(..)) => {
            context.template.attribute_code(attribute).and_then(string_value).map(str::to_owned)
        }
        _ => None,
    }
}
