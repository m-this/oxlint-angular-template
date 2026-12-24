//! The rules for TypeScript code only.

use super::{Build, Plugin, RuleDefinition, no_options};

mod classes;
mod no_undef_init;
mod spaced_comment;

pub(super) const ALL: [RuleDefinition; 2] = [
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
