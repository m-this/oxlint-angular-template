use regex::Regex;
use serde_json::{Map, Value};

use crate::Rule;

mod alt_text;
mod aria_tables;
mod attributes_order;
mod banana_in_box;
mod bindings;
mod button_has_type;
mod click_events_have_key_events;
mod conditional_complexity;
mod cyclomatic_complexity;
mod directive_names;
mod elements;
mod elements_content;
mod eqeqeq;
mod expressions;
#[cfg(test)]
mod fix_tests;
mod i18n;
mod interactive_supports_focus;
mod label_has_associated_control;
mod lines;
mod max_len;
mod max_lines;
mod mouse_events_have_key_events;
mod no_any;
mod no_autofocus;
mod no_call_expression;
mod no_distracting_elements;
mod no_duplicate_attributes;
mod no_empty_control_flow;
mod no_inline_styles;
mod no_interpolation_in_attributes;
mod no_multi_token_class_key;
mod no_negated_async;
mod no_nested_tags;
mod no_non_null_assertion;
mod no_outerhtml;
mod no_positive_tabindex;
mod no_restricted_syntax;
mod prefer_at_else;
mod prefer_at_empty;
mod prefer_built_in_pipes;
mod prefer_class_binding;
mod prefer_contextual_for_variables;
mod prefer_control_flow;
mod prefer_let_for_async_pipe;
mod prefer_ngsrc;
mod prefer_self_closing_tags;
mod prefer_static_string_properties;
mod prefer_style_binding;
mod prefer_template_literal;
mod require_switch_default;
mod role_has_required_aria;
mod selector;
mod syntax_tree;
mod table_scope;
#[cfg(test)]
mod tests;
mod translations;
mod use_track_by_function;
mod valid_aria;
mod views;

type Options = Map<String, Value>;
type BuildResult = Result<Box<dyn Rule>, String>;

pub(crate) struct RuleDefinition {
    pub(crate) name: &'static str,
    /// In angular-eslint's `templateRecommended`.
    pub(crate) is_recommended: bool,
    pub(crate) build: Build,
}

/// Makes a rule from what follows its severity in a configuration.
pub(crate) enum Build {
    /// One object, or nothing.
    Named(fn(&Options) -> BuildResult),
    /// A list, as rules of ESLint itself may take.
    Listed(fn(&[Value]) -> BuildResult),
}

pub(crate) const ALL: [RuleDefinition; 47] = [
    RuleDefinition {
        name: "alt-text",
        is_recommended: false,
        build: Build::Named(|options| no_options(options, alt_text::AltText)),
    },
    RuleDefinition {
        name: "attributes-order",
        is_recommended: false,
        build: Build::Named(|options| {
            Ok(Box::new(attributes_order::AttributesOrder::new(options)?))
        }),
    },
    RuleDefinition {
        name: "banana-in-box",
        is_recommended: true,
        build: Build::Named(|options| no_options(options, banana_in_box::BananaInBox)),
    },
    RuleDefinition {
        name: "button-has-type",
        is_recommended: false,
        build: Build::Named(|options| Ok(Box::new(button_has_type::ButtonHasType::new(options)?))),
    },
    RuleDefinition {
        name: "click-events-have-key-events",
        is_recommended: false,
        build: Build::Named(|options| {
            Ok(Box::new(click_events_have_key_events::ClickEventsHaveKeyEvents::new(options)?))
        }),
    },
    RuleDefinition {
        name: "conditional-complexity",
        is_recommended: false,
        build: Build::Named(|options| {
            Ok(Box::new(conditional_complexity::ConditionalComplexity::new(options)?))
        }),
    },
    RuleDefinition {
        name: "cyclomatic-complexity",
        is_recommended: false,
        build: Build::Named(|options| {
            Ok(Box::new(cyclomatic_complexity::CyclomaticComplexity::new(options)?))
        }),
    },
    RuleDefinition {
        name: "elements-content",
        is_recommended: false,
        build: Build::Named(|options| {
            Ok(Box::new(elements_content::ElementsContent::new(options)?))
        }),
    },
    RuleDefinition {
        name: "eqeqeq",
        is_recommended: true,
        build: Build::Named(|options| Ok(Box::new(eqeqeq::Eqeqeq::new(options)?))),
    },
    RuleDefinition {
        name: "i18n",
        is_recommended: false,
        build: Build::Named(|options| Ok(Box::new(i18n::I18n::new(options)?))),
    },
    RuleDefinition {
        name: "interactive-supports-focus",
        is_recommended: false,
        build: Build::Named(|options| {
            Ok(Box::new(interactive_supports_focus::InteractiveSupportsFocus::new(options)?))
        }),
    },
    RuleDefinition {
        name: "label-has-associated-control",
        is_recommended: false,
        build: Build::Named(|options| {
            Ok(Box::new(label_has_associated_control::LabelHasAssociatedControl::new(options)?))
        }),
    },
    RuleDefinition {
        name: "max-len",
        is_recommended: false,
        build: Build::Listed(|options| Ok(Box::new(max_len::MaxLen::new(options)?))),
    },
    RuleDefinition {
        name: "max-lines",
        is_recommended: false,
        build: Build::Listed(|options| Ok(Box::new(max_lines::MaxLines::new(options)?))),
    },
    RuleDefinition {
        name: "mouse-events-have-key-events",
        is_recommended: false,
        build: Build::Named(|options| {
            no_options(options, mouse_events_have_key_events::MouseEventsHaveKeyEvents)
        }),
    },
    RuleDefinition {
        name: "no-any",
        is_recommended: false,
        build: Build::Named(|options| no_options(options, no_any::NoAny)),
    },
    RuleDefinition {
        name: "no-autofocus",
        is_recommended: false,
        build: Build::Named(|options| no_options(options, no_autofocus::NoAutofocus)),
    },
    RuleDefinition {
        name: "no-call-expression",
        is_recommended: false,
        build: Build::Named(|options| {
            Ok(Box::new(no_call_expression::NoCallExpression::new(options)?))
        }),
    },
    RuleDefinition {
        name: "no-distracting-elements",
        is_recommended: false,
        build: Build::Named(|options| {
            no_options(options, no_distracting_elements::NoDistractingElements)
        }),
    },
    RuleDefinition {
        name: "no-duplicate-attributes",
        is_recommended: false,
        build: Build::Named(|options| {
            Ok(Box::new(no_duplicate_attributes::NoDuplicateAttributes::new(options)?))
        }),
    },
    RuleDefinition {
        name: "no-empty-control-flow",
        is_recommended: false,
        build: Build::Named(|options| {
            no_options(options, no_empty_control_flow::NoEmptyControlFlow)
        }),
    },
    RuleDefinition {
        name: "no-inline-styles",
        is_recommended: false,
        build: Build::Named(|options| {
            Ok(Box::new(no_inline_styles::NoInlineStyles::new(options)?))
        }),
    },
    RuleDefinition {
        name: "no-interpolation-in-attributes",
        is_recommended: false,
        build: Build::Named(|options| {
            Ok(Box::new(no_interpolation_in_attributes::NoInterpolationInAttributes::new(options)?))
        }),
    },
    RuleDefinition {
        name: "no-multi-token-class-key",
        is_recommended: false,
        build: Build::Named(|options| {
            no_options(options, no_multi_token_class_key::NoMultiTokenClassKey)
        }),
    },
    RuleDefinition {
        name: "no-negated-async",
        is_recommended: true,
        build: Build::Named(|options| no_options(options, no_negated_async::NoNegatedAsync)),
    },
    RuleDefinition {
        name: "no-nested-tags",
        is_recommended: false,
        build: Build::Named(|options| no_options(options, no_nested_tags::NoNestedTags)),
    },
    RuleDefinition {
        name: "no-non-null-assertion",
        is_recommended: false,
        build: Build::Named(|options| {
            no_options(options, no_non_null_assertion::NoNonNullAssertion)
        }),
    },
    RuleDefinition {
        name: "no-outerhtml",
        is_recommended: false,
        build: Build::Named(|options| no_options(options, no_outerhtml::NoOuterhtml)),
    },
    RuleDefinition {
        name: "no-positive-tabindex",
        is_recommended: false,
        build: Build::Named(|options| {
            no_options(options, no_positive_tabindex::NoPositiveTabindex)
        }),
    },
    RuleDefinition {
        name: "no-restricted-syntax",
        is_recommended: false,
        build: Build::Listed(|options| {
            Ok(Box::new(no_restricted_syntax::NoRestrictedSyntax::new(options)?))
        }),
    },
    RuleDefinition {
        name: "prefer-at-else",
        is_recommended: false,
        build: Build::Named(|options| no_options(options, prefer_at_else::PreferAtElse)),
    },
    RuleDefinition {
        name: "prefer-at-empty",
        is_recommended: false,
        build: Build::Named(|options| no_options(options, prefer_at_empty::PreferAtEmpty)),
    },
    RuleDefinition {
        name: "prefer-built-in-pipes",
        is_recommended: false,
        build: Build::Named(|options| {
            Ok(Box::new(prefer_built_in_pipes::PreferBuiltInPipes::new(options)?))
        }),
    },
    RuleDefinition {
        name: "prefer-class-binding",
        is_recommended: false,
        build: Build::Named(|options| {
            no_options(options, prefer_class_binding::PreferClassBinding)
        }),
    },
    RuleDefinition {
        name: "prefer-contextual-for-variables",
        is_recommended: false,
        build: Build::Named(|options| {
            Ok(Box::new(prefer_contextual_for_variables::PreferContextualForVariables::new(
                options,
            )?))
        }),
    },
    RuleDefinition {
        name: "prefer-control-flow",
        is_recommended: true,
        build: Build::Named(|options| no_options(options, prefer_control_flow::PreferControlFlow)),
    },
    RuleDefinition {
        name: "prefer-let-for-async-pipe",
        is_recommended: false,
        build: Build::Named(|options| {
            no_options(options, prefer_let_for_async_pipe::PreferLetForAsyncPipe)
        }),
    },
    RuleDefinition {
        name: "prefer-ngsrc",
        is_recommended: false,
        build: Build::Named(|options| no_options(options, prefer_ngsrc::PreferNgsrc)),
    },
    RuleDefinition {
        name: "prefer-self-closing-tags",
        is_recommended: false,
        build: Build::Named(|options| {
            no_options(options, prefer_self_closing_tags::PreferSelfClosingTags)
        }),
    },
    RuleDefinition {
        name: "prefer-static-string-properties",
        is_recommended: false,
        build: Build::Named(|options| {
            Ok(Box::new(prefer_static_string_properties::PreferStaticStringProperties::new(
                options,
            )?))
        }),
    },
    RuleDefinition {
        name: "prefer-style-binding",
        is_recommended: false,
        build: Build::Named(|options| {
            Ok(Box::new(prefer_style_binding::PreferStyleBinding::new(options)?))
        }),
    },
    RuleDefinition {
        name: "prefer-template-literal",
        is_recommended: false,
        build: Build::Named(|options| {
            no_options(options, prefer_template_literal::PreferTemplateLiteral)
        }),
    },
    RuleDefinition {
        name: "require-switch-default",
        is_recommended: false,
        build: Build::Named(|options| {
            no_options(options, require_switch_default::RequireSwitchDefault)
        }),
    },
    RuleDefinition {
        name: "role-has-required-aria",
        is_recommended: false,
        build: Build::Named(|options| {
            no_options(options, role_has_required_aria::RoleHasRequiredAria)
        }),
    },
    RuleDefinition {
        name: "table-scope",
        is_recommended: false,
        build: Build::Named(|options| no_options(options, table_scope::TableScope)),
    },
    RuleDefinition {
        name: "use-track-by-function",
        is_recommended: false,
        build: Build::Named(|options| {
            Ok(Box::new(use_track_by_function::UseTrackByFunction::new(options)?))
        }),
    },
    RuleDefinition {
        name: "valid-aria",
        is_recommended: false,
        build: Build::Named(|options| no_options(options, valid_aria::ValidAria)),
    },
];

fn no_options(options: &Options, rule: impl Rule + 'static) -> BuildResult {
    known_options(options, &[])?;
    Ok(Box::new(rule))
}

fn known_options(options: &Options, known: &[&str]) -> Result<(), String> {
    match options.keys().find(|key| !known.contains(&key.as_str())) {
        Some(key) => Err(format!("unknown option \"{key}\"")),
        None => Ok(()),
    }
}

/// The array of names in an option, empty without it.
fn names(options: &Options, option: &str) -> Result<Vec<String>, String> {
    let invalid = || format!("\"{option}\" must be an array of names");
    let Some(value) = options.get(option) else { return Ok(Vec::new()) };
    let names = value.as_array().ok_or_else(invalid)?.iter();
    names.map(|name| name.as_str().map(str::to_owned).ok_or_else(invalid)).collect()
}

fn flag(options: &Options, option: &str, default: bool) -> Result<bool, String> {
    match options.get(option) {
        None => Ok(default),
        Some(Value::Bool(flag)) => Ok(*flag),
        Some(_) => Err(format!("\"{option}\" must be true or false")),
    }
}

fn text(options: &Options, option: &str) -> Result<Option<String>, String> {
    match options.get(option) {
        None => Ok(None),
        Some(Value::String(text)) => Ok(Some(text.clone())),
        Some(_) => Err(format!("\"{option}\" must be a string")),
    }
}

/// A regular expression, in the syntax of the `regex` crate: it has no lookaround.
fn pattern(options: &Options, option: &str) -> Result<Option<Regex>, String> {
    let Some(pattern) = text(options, option)? else { return Ok(None) };
    let regex = Regex::new(&pattern).map_err(|error| format!("\"{option}\": {error}"))?;
    Ok(Some(regex))
}

/// A limit of at least 1.
fn limit(options: &Options, option: &str, default: u32) -> Result<u32, String> {
    match options.get(option) {
        None => Ok(default),
        Some(value) => value
            .as_u64()
            .and_then(|limit| u32::try_from(limit).ok())
            .filter(|&limit| limit > 0)
            .ok_or_else(|| format!("\"{option}\" must be a whole number, 1 or more")),
    }
}

/// A whole number, 0 included.
fn whole(value: &Value, option: &str) -> Result<usize, String> {
    let number = value.as_u64().and_then(|number| usize::try_from(number).ok());
    number.ok_or_else(|| format!("\"{option}\" must be a whole number"))
}

fn whole_option(options: &Options, option: &str, default: usize) -> Result<usize, String> {
    options.get(option).map_or(Ok(default), |value| whole(value, option))
}
