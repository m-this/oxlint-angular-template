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
mod estree;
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
mod typescript;
mod use_track_by_function;
mod valid_aria;
mod views;

type Options = Map<String, Value>;
type BuildResult = Result<Box<dyn Rule>, String>;

pub(crate) use syntax_tree::Tree;

/// The plugin reports name, wherever a rule comes from.
pub(crate) const REPORTED_PLUGIN: &str = "angular-template";

pub(crate) struct RuleDefinition {
    pub(crate) name: &'static str,
    pub(crate) plugin: Plugin,
    /// In angular-eslint's `templateRecommended`.
    pub(crate) is_recommended: bool,
    pub(crate) build: Build,
}

/// Where a rule comes from, which tells the files it is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Plugin {
    /// `@angular-eslint/eslint-plugin-template`, and the rules of ESLint for templates only.
    Template,
    /// ESLint, on TypeScript code.
    Core,
    /// `@angular-eslint/eslint-plugin`.
    Angular,
    /// `@typescript-eslint/eslint-plugin`.
    TypeScript,
}

impl Plugin {
    /// What ESLint and oxlint write before the name of a rule in TypeScript code. Empty for a rule
    /// that never checks it.
    fn prefixes(self) -> &'static [&'static str] {
        match self {
            Self::Template => &[],
            Self::Core => &["", "eslint/"],
            Self::Angular => &["@angular-eslint/"],
            Self::TypeScript => &["@typescript-eslint/", "typescript/"],
        }
    }

    /// Whether its rules check TypeScript code, and not templates.
    pub(crate) fn is_for_typescript(self) -> bool {
        self != Self::Template
    }
}

impl RuleDefinition {
    /// Whether `written` is its name in TypeScript code.
    pub(crate) fn is_named(&self, written: &str) -> bool {
        let mut names = self.plugin.prefixes().iter().filter_map(|it| written.strip_prefix(it));
        names.any(|name| name == self.name)
    }

    /// Whether a rule for templates has the same name, which is then that one without a plugin.
    pub(crate) fn needs_plugin(&self) -> bool {
        self.plugin.is_for_typescript() && TEMPLATE.iter().any(|it| it.name == self.name)
    }

    /// The plugin reports name: ESLint for a rule that shares its name with one for templates, as
    /// a configuration has to.
    pub(crate) fn reported_plugin(&self) -> &'static str {
        if self.needs_plugin() { "eslint" } else { REPORTED_PLUGIN }
    }
}

/// Every rule, those for templates first.
pub(crate) fn all() -> impl Iterator<Item = &'static RuleDefinition> {
    TEMPLATE.iter().chain(&typescript::ALL)
}

/// Makes a rule from what follows its severity in a configuration.
pub(crate) enum Build {
    /// One object, or nothing.
    Named(fn(&Options) -> BuildResult),
    /// A list, as rules of ESLint itself may take.
    Listed(fn(&[Value]) -> BuildResult),
}

const TEMPLATE: [RuleDefinition; 47] = [
    RuleDefinition {
        name: "alt-text",
        plugin: Plugin::Template,
        is_recommended: false,
        build: Build::Named(|options| no_options(options, alt_text::AltText)),
    },
    RuleDefinition {
        name: "attributes-order",
        plugin: Plugin::Template,
        is_recommended: false,
        build: Build::Named(|options| {
            Ok(Box::new(attributes_order::AttributesOrder::new(options)?))
        }),
    },
    RuleDefinition {
        name: "banana-in-box",
        plugin: Plugin::Template,
        is_recommended: true,
        build: Build::Named(|options| no_options(options, banana_in_box::BananaInBox)),
    },
    RuleDefinition {
        name: "button-has-type",
        plugin: Plugin::Template,
        is_recommended: false,
        build: Build::Named(|options| Ok(Box::new(button_has_type::ButtonHasType::new(options)?))),
    },
    RuleDefinition {
        name: "click-events-have-key-events",
        plugin: Plugin::Template,
        is_recommended: false,
        build: Build::Named(|options| {
            Ok(Box::new(click_events_have_key_events::ClickEventsHaveKeyEvents::new(options)?))
        }),
    },
    RuleDefinition {
        name: "conditional-complexity",
        plugin: Plugin::Template,
        is_recommended: false,
        build: Build::Named(|options| {
            Ok(Box::new(conditional_complexity::ConditionalComplexity::new(options)?))
        }),
    },
    RuleDefinition {
        name: "cyclomatic-complexity",
        plugin: Plugin::Template,
        is_recommended: false,
        build: Build::Named(|options| {
            Ok(Box::new(cyclomatic_complexity::CyclomaticComplexity::new(options)?))
        }),
    },
    RuleDefinition {
        name: "elements-content",
        plugin: Plugin::Template,
        is_recommended: false,
        build: Build::Named(|options| {
            Ok(Box::new(elements_content::ElementsContent::new(options)?))
        }),
    },
    RuleDefinition {
        name: "eqeqeq",
        plugin: Plugin::Template,
        is_recommended: true,
        build: Build::Named(|options| Ok(Box::new(eqeqeq::Eqeqeq::new(options)?))),
    },
    RuleDefinition {
        name: "i18n",
        plugin: Plugin::Template,
        is_recommended: false,
        build: Build::Named(|options| Ok(Box::new(i18n::I18n::new(options)?))),
    },
    RuleDefinition {
        name: "interactive-supports-focus",
        plugin: Plugin::Template,
        is_recommended: false,
        build: Build::Named(|options| {
            Ok(Box::new(interactive_supports_focus::InteractiveSupportsFocus::new(options)?))
        }),
    },
    RuleDefinition {
        name: "label-has-associated-control",
        plugin: Plugin::Template,
        is_recommended: false,
        build: Build::Named(|options| {
            Ok(Box::new(label_has_associated_control::LabelHasAssociatedControl::new(options)?))
        }),
    },
    RuleDefinition {
        name: "max-len",
        plugin: Plugin::Template,
        is_recommended: false,
        build: Build::Listed(|options| Ok(Box::new(max_len::MaxLen::new(options)?))),
    },
    RuleDefinition {
        name: "max-lines",
        plugin: Plugin::Template,
        is_recommended: false,
        build: Build::Listed(|options| Ok(Box::new(max_lines::MaxLines::new(options)?))),
    },
    RuleDefinition {
        name: "mouse-events-have-key-events",
        plugin: Plugin::Template,
        is_recommended: false,
        build: Build::Named(|options| {
            no_options(options, mouse_events_have_key_events::MouseEventsHaveKeyEvents)
        }),
    },
    RuleDefinition {
        name: "no-any",
        plugin: Plugin::Template,
        is_recommended: false,
        build: Build::Named(|options| no_options(options, no_any::NoAny)),
    },
    RuleDefinition {
        name: "no-autofocus",
        plugin: Plugin::Template,
        is_recommended: false,
        build: Build::Named(|options| no_options(options, no_autofocus::NoAutofocus)),
    },
    RuleDefinition {
        name: "no-call-expression",
        plugin: Plugin::Template,
        is_recommended: false,
        build: Build::Named(|options| {
            Ok(Box::new(no_call_expression::NoCallExpression::new(options)?))
        }),
    },
    RuleDefinition {
        name: "no-distracting-elements",
        plugin: Plugin::Template,
        is_recommended: false,
        build: Build::Named(|options| {
            no_options(options, no_distracting_elements::NoDistractingElements)
        }),
    },
    RuleDefinition {
        name: "no-duplicate-attributes",
        plugin: Plugin::Template,
        is_recommended: false,
        build: Build::Named(|options| {
            Ok(Box::new(no_duplicate_attributes::NoDuplicateAttributes::new(options)?))
        }),
    },
    RuleDefinition {
        name: "no-empty-control-flow",
        plugin: Plugin::Template,
        is_recommended: false,
        build: Build::Named(|options| {
            no_options(options, no_empty_control_flow::NoEmptyControlFlow)
        }),
    },
    RuleDefinition {
        name: "no-inline-styles",
        plugin: Plugin::Template,
        is_recommended: false,
        build: Build::Named(|options| {
            Ok(Box::new(no_inline_styles::NoInlineStyles::new(options)?))
        }),
    },
    RuleDefinition {
        name: "no-interpolation-in-attributes",
        plugin: Plugin::Template,
        is_recommended: false,
        build: Build::Named(|options| {
            Ok(Box::new(no_interpolation_in_attributes::NoInterpolationInAttributes::new(options)?))
        }),
    },
    RuleDefinition {
        name: "no-multi-token-class-key",
        plugin: Plugin::Template,
        is_recommended: false,
        build: Build::Named(|options| {
            no_options(options, no_multi_token_class_key::NoMultiTokenClassKey)
        }),
    },
    RuleDefinition {
        name: "no-negated-async",
        plugin: Plugin::Template,
        is_recommended: true,
        build: Build::Named(|options| no_options(options, no_negated_async::NoNegatedAsync)),
    },
    RuleDefinition {
        name: "no-nested-tags",
        plugin: Plugin::Template,
        is_recommended: false,
        build: Build::Named(|options| no_options(options, no_nested_tags::NoNestedTags)),
    },
    RuleDefinition {
        name: "no-non-null-assertion",
        plugin: Plugin::Template,
        is_recommended: false,
        build: Build::Named(|options| {
            no_options(options, no_non_null_assertion::NoNonNullAssertion)
        }),
    },
    RuleDefinition {
        name: "no-outerhtml",
        plugin: Plugin::Template,
        is_recommended: false,
        build: Build::Named(|options| no_options(options, no_outerhtml::NoOuterhtml)),
    },
    RuleDefinition {
        name: "no-positive-tabindex",
        plugin: Plugin::Template,
        is_recommended: false,
        build: Build::Named(|options| {
            no_options(options, no_positive_tabindex::NoPositiveTabindex)
        }),
    },
    RuleDefinition {
        name: "no-restricted-syntax",
        plugin: Plugin::Template,
        is_recommended: false,
        build: Build::Listed(|options| {
            Ok(Box::new(no_restricted_syntax::NoRestrictedSyntax::for_templates(options)?))
        }),
    },
    RuleDefinition {
        name: "prefer-at-else",
        plugin: Plugin::Template,
        is_recommended: false,
        build: Build::Named(|options| no_options(options, prefer_at_else::PreferAtElse)),
    },
    RuleDefinition {
        name: "prefer-at-empty",
        plugin: Plugin::Template,
        is_recommended: false,
        build: Build::Named(|options| no_options(options, prefer_at_empty::PreferAtEmpty)),
    },
    RuleDefinition {
        name: "prefer-built-in-pipes",
        plugin: Plugin::Template,
        is_recommended: false,
        build: Build::Named(|options| {
            Ok(Box::new(prefer_built_in_pipes::PreferBuiltInPipes::new(options)?))
        }),
    },
    RuleDefinition {
        name: "prefer-class-binding",
        plugin: Plugin::Template,
        is_recommended: false,
        build: Build::Named(|options| {
            no_options(options, prefer_class_binding::PreferClassBinding)
        }),
    },
    RuleDefinition {
        name: "prefer-contextual-for-variables",
        plugin: Plugin::Template,
        is_recommended: false,
        build: Build::Named(|options| {
            Ok(Box::new(prefer_contextual_for_variables::PreferContextualForVariables::new(
                options,
            )?))
        }),
    },
    RuleDefinition {
        name: "prefer-control-flow",
        plugin: Plugin::Template,
        is_recommended: true,
        build: Build::Named(|options| no_options(options, prefer_control_flow::PreferControlFlow)),
    },
    RuleDefinition {
        name: "prefer-let-for-async-pipe",
        plugin: Plugin::Template,
        is_recommended: false,
        build: Build::Named(|options| {
            no_options(options, prefer_let_for_async_pipe::PreferLetForAsyncPipe)
        }),
    },
    RuleDefinition {
        name: "prefer-ngsrc",
        plugin: Plugin::Template,
        is_recommended: false,
        build: Build::Named(|options| no_options(options, prefer_ngsrc::PreferNgsrc)),
    },
    RuleDefinition {
        name: "prefer-self-closing-tags",
        plugin: Plugin::Template,
        is_recommended: false,
        build: Build::Named(|options| {
            no_options(options, prefer_self_closing_tags::PreferSelfClosingTags)
        }),
    },
    RuleDefinition {
        name: "prefer-static-string-properties",
        plugin: Plugin::Template,
        is_recommended: false,
        build: Build::Named(|options| {
            Ok(Box::new(prefer_static_string_properties::PreferStaticStringProperties::new(
                options,
            )?))
        }),
    },
    RuleDefinition {
        name: "prefer-style-binding",
        plugin: Plugin::Template,
        is_recommended: false,
        build: Build::Named(|options| {
            Ok(Box::new(prefer_style_binding::PreferStyleBinding::new(options)?))
        }),
    },
    RuleDefinition {
        name: "prefer-template-literal",
        plugin: Plugin::Template,
        is_recommended: false,
        build: Build::Named(|options| {
            no_options(options, prefer_template_literal::PreferTemplateLiteral)
        }),
    },
    RuleDefinition {
        name: "require-switch-default",
        plugin: Plugin::Template,
        is_recommended: false,
        build: Build::Named(|options| {
            no_options(options, require_switch_default::RequireSwitchDefault)
        }),
    },
    RuleDefinition {
        name: "role-has-required-aria",
        plugin: Plugin::Template,
        is_recommended: false,
        build: Build::Named(|options| {
            no_options(options, role_has_required_aria::RoleHasRequiredAria)
        }),
    },
    RuleDefinition {
        name: "table-scope",
        plugin: Plugin::Template,
        is_recommended: false,
        build: Build::Named(|options| no_options(options, table_scope::TableScope)),
    },
    RuleDefinition {
        name: "use-track-by-function",
        plugin: Plugin::Template,
        is_recommended: false,
        build: Build::Named(|options| {
            Ok(Box::new(use_track_by_function::UseTrackByFunction::new(options)?))
        }),
    },
    RuleDefinition {
        name: "valid-aria",
        plugin: Plugin::Template,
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
