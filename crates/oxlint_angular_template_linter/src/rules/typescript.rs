//! The rules for TypeScript code only.

use super::{Build, Plugin, RuleDefinition, max_len, no_options, no_restricted_syntax};

mod bindings;
mod class_suffix;
mod classes;
mod element_selector;
mod implements;
mod lifecycle;
mod metadata;
mod naming_convention;
mod native_events;
mod no_undef_init;
mod prefer_inject;
mod signals;
mod spaced_comment;
#[cfg(test)]
mod tests;

pub(super) const ALL: [RuleDefinition; 25] = [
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
        name: "contextual-lifecycle",
        plugin: Plugin::Angular,
        is_recommended: false,
        build: Build::Named(|options| no_options(options, lifecycle::ContextualLifecycle)),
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
        name: "max-len",
        plugin: Plugin::Core,
        is_recommended: false,
        build: Build::Listed(|options| Ok(Box::new(max_len::MaxLen::new(options)?))),
    },
    RuleDefinition {
        name: "naming-convention",
        plugin: Plugin::TypeScript,
        is_recommended: false,
        build: Build::Listed(|options| {
            Ok(Box::new(naming_convention::NamingConvention::new(options)?))
        }),
    },
    RuleDefinition {
        name: "no-empty-lifecycle-method",
        plugin: Plugin::Angular,
        is_recommended: false,
        build: Build::Named(|options| {
            no_options(options, lifecycle::NoEmptyLifecycleMethod::new()?)
        }),
    },
    RuleDefinition {
        name: "no-input-rename",
        plugin: Plugin::Angular,
        is_recommended: false,
        build: Build::Named(|options| Ok(Box::new(bindings::NoRename::inputs(options)?))),
    },
    RuleDefinition {
        name: "no-inputs-metadata-property",
        plugin: Plugin::Angular,
        is_recommended: false,
        build: Build::Named(|options| {
            let message = "Use `@Input` rather than the `inputs` metadata property";
            no_options(options, bindings::NoMetadataProperty::new("inputs", message)?)
        }),
    },
    RuleDefinition {
        name: "no-output-native",
        plugin: Plugin::Angular,
        is_recommended: false,
        build: Build::Named(|options| no_options(options, bindings::NoOutputNative::new()?)),
    },
    RuleDefinition {
        name: "no-output-on-prefix",
        plugin: Plugin::Angular,
        is_recommended: false,
        build: Build::Named(|options| no_options(options, bindings::NoOutputOnPrefix::new()?)),
    },
    RuleDefinition {
        name: "no-output-rename",
        plugin: Plugin::Angular,
        is_recommended: false,
        build: Build::Named(|options| Ok(Box::new(bindings::NoRename::outputs(options)?))),
    },
    RuleDefinition {
        name: "no-outputs-metadata-property",
        plugin: Plugin::Angular,
        is_recommended: false,
        build: Build::Named(|options| {
            let message = "Use `@Output` rather than the `outputs` metadata property";
            no_options(options, bindings::NoMetadataProperty::new("outputs", message)?)
        }),
    },
    RuleDefinition {
        name: "no-restricted-syntax",
        plugin: Plugin::Core,
        is_recommended: false,
        build: Build::Listed(|options| {
            Ok(Box::new(no_restricted_syntax::NoRestrictedSyntax::for_typescript(options)?))
        }),
    },
    RuleDefinition {
        name: "no-undef-init",
        plugin: Plugin::Core,
        is_recommended: false,
        build: Build::Named(|options| no_options(options, no_undef_init::NoUndefInit)),
    },
    RuleDefinition {
        name: "prefer-inject",
        plugin: Plugin::Angular,
        is_recommended: false,
        build: Build::Named(|options| no_options(options, prefer_inject::PreferInject::new()?)),
    },
    RuleDefinition {
        name: "prefer-on-push-component-change-detection",
        plugin: Plugin::Angular,
        is_recommended: false,
        build: Build::Named(|options| Ok(Box::new(metadata::PreferOnPush::new(options)?))),
    },
    RuleDefinition {
        name: "prefer-output-emitter-ref",
        plugin: Plugin::Angular,
        is_recommended: false,
        build: Build::Named(|options| no_options(options, signals::PreferOutputEmitterRef::new()?)),
    },
    RuleDefinition {
        name: "prefer-output-readonly",
        plugin: Plugin::Angular,
        is_recommended: false,
        build: Build::Named(|options| no_options(options, signals::PreferOutputReadonly::new()?)),
    },
    RuleDefinition {
        name: "prefer-signals",
        plugin: Plugin::Angular,
        is_recommended: false,
        build: Build::Named(|options| Ok(Box::new(signals::PreferSignals::new(options)?))),
    },
    RuleDefinition {
        name: "prefer-standalone",
        plugin: Plugin::Angular,
        is_recommended: false,
        build: Build::Named(|options| Ok(Box::new(metadata::PreferStandalone::new(options)?))),
    },
    RuleDefinition {
        name: "spaced-comment",
        plugin: Plugin::Core,
        is_recommended: false,
        build: Build::Listed(|options| Ok(Box::new(spaced_comment::SpacedComment::new(options)?))),
    },
    RuleDefinition {
        name: "use-lifecycle-interface",
        plugin: Plugin::Angular,
        is_recommended: false,
        build: Build::Named(|options| no_options(options, lifecycle::UseLifecycleInterface)),
    },
    RuleDefinition {
        name: "use-pipe-transform-interface",
        plugin: Plugin::Angular,
        is_recommended: false,
        build: Build::Named(|options| no_options(options, metadata::UsePipeTransformInterface)),
    },
];
