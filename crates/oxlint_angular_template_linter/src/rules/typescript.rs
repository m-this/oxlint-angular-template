//! The rules for TypeScript code only.

use super::{Build, Plugin, RuleDefinition, no_options};

mod class_suffix;
mod classes;
mod element_selector;
mod no_undef_init;
mod spaced_comment;

pub(super) const ALL: [RuleDefinition; 6] = [
    RuleDefinition {
        name: "component-class-suffix",
        plugin: Plugin::Angular,
        is_recommended: false,
        build: Build::Named(|options| {
            Ok(Box::new(class_suffix::ClassSuffix::new("Component", options)?))
        }),
    },
    RuleDefinition {
        name: "component-selector",
        plugin: Plugin::Angular,
        is_recommended: false,
        build: Build::Listed(|options| {
            Ok(Box::new(element_selector::ElementSelector::new("Component", options)?))
        }),
    },
    RuleDefinition {
        name: "directive-class-suffix",
        plugin: Plugin::Angular,
        is_recommended: false,
        build: Build::Named(|options| {
            Ok(Box::new(class_suffix::ClassSuffix::new("Directive", options)?))
        }),
    },
    RuleDefinition {
        name: "directive-selector",
        plugin: Plugin::Angular,
        is_recommended: false,
        build: Build::Listed(|options| {
            Ok(Box::new(element_selector::ElementSelector::new("Directive", options)?))
        }),
    },
    RuleDefinition {
        name: "no-undef-init",
        plugin: Plugin::Core,
        is_recommended: false,
        build: Build::Named(|options| no_options(options, no_undef_init::NoUndefInit)),
    },
    RuleDefinition {
        name: "spaced-comment",
        plugin: Plugin::Core,
        is_recommended: false,
        build: Build::Listed(|options| Ok(Box::new(spaced_comment::SpacedComment::new(options)?))),
    },
];
