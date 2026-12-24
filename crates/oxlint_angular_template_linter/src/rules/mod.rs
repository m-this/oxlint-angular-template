use serde_json::{Map, Value};

use crate::Rule;

mod alt_text;
mod aria_tables;
mod banana_in_box;
mod button_has_type;
mod click_events_have_key_events;
mod elements;
mod elements_content;
mod eqeqeq;
mod expressions;
mod interactive_supports_focus;
mod label_has_associated_control;
mod mouse_events_have_key_events;
mod no_autofocus;
mod no_distracting_elements;
mod no_interpolation_in_attributes;
mod no_negated_async;
mod prefer_at_else;
mod prefer_contextual_for_variables;
mod prefer_control_flow;
mod prefer_static_string_properties;
mod require_switch_default;
mod role_has_required_aria;
mod table_scope;
#[cfg(test)]
mod tests;
mod valid_aria;

type Options = Map<String, Value>;

pub(crate) struct RuleDefinition {
    pub(crate) name: &'static str,
    /// In angular-eslint's `templateRecommended`.
    pub(crate) is_recommended: bool,
    pub(crate) build: fn(&Options) -> Result<Box<dyn Rule>, String>,
}

pub(crate) const ALL: [RuleDefinition; 21] = [
    RuleDefinition {
        name: "alt-text",
        is_recommended: false,
        build: |options| no_options(options, alt_text::AltText),
    },
    RuleDefinition {
        name: "banana-in-box",
        is_recommended: true,
        build: |options| no_options(options, banana_in_box::BananaInBox),
    },
    RuleDefinition {
        name: "button-has-type",
        is_recommended: false,
        build: |options| Ok(Box::new(button_has_type::ButtonHasType::new(options)?)),
    },
    RuleDefinition {
        name: "click-events-have-key-events",
        is_recommended: false,
        build: |options| {
            Ok(Box::new(click_events_have_key_events::ClickEventsHaveKeyEvents::new(options)?))
        },
    },
    RuleDefinition {
        name: "elements-content",
        is_recommended: false,
        build: |options| Ok(Box::new(elements_content::ElementsContent::new(options)?)),
    },
    RuleDefinition {
        name: "eqeqeq",
        is_recommended: true,
        build: |options| Ok(Box::new(eqeqeq::Eqeqeq::new(options)?)),
    },
    RuleDefinition {
        name: "interactive-supports-focus",
        is_recommended: false,
        build: |options| {
            Ok(Box::new(interactive_supports_focus::InteractiveSupportsFocus::new(options)?))
        },
    },
    RuleDefinition {
        name: "label-has-associated-control",
        is_recommended: false,
        build: |options| {
            Ok(Box::new(label_has_associated_control::LabelHasAssociatedControl::new(options)?))
        },
    },
    RuleDefinition {
        name: "mouse-events-have-key-events",
        is_recommended: false,
        build: |options| {
            no_options(options, mouse_events_have_key_events::MouseEventsHaveKeyEvents)
        },
    },
    RuleDefinition {
        name: "no-autofocus",
        is_recommended: false,
        build: |options| no_options(options, no_autofocus::NoAutofocus),
    },
    RuleDefinition {
        name: "no-distracting-elements",
        is_recommended: false,
        build: |options| no_options(options, no_distracting_elements::NoDistractingElements),
    },
    RuleDefinition {
        name: "no-interpolation-in-attributes",
        is_recommended: false,
        build: |options| {
            Ok(Box::new(no_interpolation_in_attributes::NoInterpolationInAttributes::new(options)?))
        },
    },
    RuleDefinition {
        name: "no-negated-async",
        is_recommended: true,
        build: |options| no_options(options, no_negated_async::NoNegatedAsync),
    },
    RuleDefinition {
        name: "prefer-at-else",
        is_recommended: false,
        build: |options| no_options(options, prefer_at_else::PreferAtElse),
    },
    RuleDefinition {
        name: "prefer-contextual-for-variables",
        is_recommended: false,
        build: |options| {
            Ok(Box::new(prefer_contextual_for_variables::PreferContextualForVariables::new(
                options,
            )?))
        },
    },
    RuleDefinition {
        name: "prefer-control-flow",
        is_recommended: true,
        build: |options| no_options(options, prefer_control_flow::PreferControlFlow),
    },
    RuleDefinition {
        name: "prefer-static-string-properties",
        is_recommended: false,
        build: |options| {
            Ok(Box::new(prefer_static_string_properties::PreferStaticStringProperties::new(
                options,
            )?))
        },
    },
    RuleDefinition {
        name: "require-switch-default",
        is_recommended: false,
        build: |options| no_options(options, require_switch_default::RequireSwitchDefault),
    },
    RuleDefinition {
        name: "role-has-required-aria",
        is_recommended: false,
        build: |options| no_options(options, role_has_required_aria::RoleHasRequiredAria),
    },
    RuleDefinition {
        name: "table-scope",
        is_recommended: false,
        build: |options| no_options(options, table_scope::TableScope),
    },
    RuleDefinition {
        name: "valid-aria",
        is_recommended: false,
        build: |options| no_options(options, valid_aria::ValidAria),
    },
];

fn no_options(options: &Options, rule: impl Rule + 'static) -> Result<Box<dyn Rule>, String> {
    known_options(options, &[])?;
    Ok(Box::new(rule))
}

fn known_options(options: &Options, known: &[&str]) -> Result<(), String> {
    match options.keys().find(|key| !known.contains(&key.as_str())) {
        Some(key) => Err(format!("unknown option \"{key}\"")),
        None => Ok(()),
    }
}

/// An option that is on or off, off without it.
fn flag(options: &Options, option: &str) -> Result<bool, String> {
    match options.get(option) {
        None => Ok(false),
        Some(Value::Bool(flag)) => Ok(*flag),
        Some(_) => Err(format!("\"{option}\" must be true or false")),
    }
}

/// The names in `ignoreWithDirectives`.
fn ignored_directives(options: &Options) -> Result<Vec<String>, String> {
    const OPTION: &str = "ignoreWithDirectives";
    let ignored = names(options, OPTION)?;
    match ignored.iter().find(|name| name.starts_with('/')) {
        Some(name) => Err(format!("\"{OPTION}\" does not support regular expressions yet: {name}")),
        None => Ok(ignored),
    }
}

/// The array of names in an option, empty without it.
fn names(options: &Options, option: &str) -> Result<Vec<String>, String> {
    let invalid = || format!("\"{option}\" must be an array of names");
    let Some(value) = options.get(option) else { return Ok(Vec::new()) };
    let names = value.as_array().ok_or_else(invalid)?.iter();
    names.map(|name| name.as_str().map(str::to_owned).ok_or_else(invalid)).collect()
}
