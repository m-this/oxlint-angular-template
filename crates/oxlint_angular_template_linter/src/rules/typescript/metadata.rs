//! The rules for the options of `@Component()`, `@Directive()` and `@Pipe()`.

use super::{
    super::{
        Options, flag, known_options,
        selector::{Language, Selector},
        syntax_tree::Value,
    },
    classes::metadata_property,
    implements::add_interface,
};
use crate::{Remedy, Rule, TypeScriptContext};

#[derive(Debug)]
pub(crate) struct PreferOnPush {
    opt_out: Selector,
    /// Without it when the configuration allows them.
    redundant: Option<Selector>,
}

impl PreferOnPush {
    pub(crate) fn new(options: &Options) -> Result<Self, String> {
        known_options(options, &["allowExplicitOnPush"])?;
        let property = metadata_property("changeDetection");
        let strategy = format!(
            "ClassDeclaration > Decorator[expression.callee.name='Component'] > CallExpression > \
             ObjectExpression > {property}[value.object.name='ChangeDetectionStrategy']"
        );
        let parse = |test| Selector::parse(&format!("{strategy}{test}"), Language::TypeScript);
        let is_allowed = flag(options, "allowExplicitOnPush", true)?;
        let redundant = parse("[value.property.name='OnPush']")?;
        Ok(Self {
            opt_out: parse("[value.property.name!='OnPush']")?,
            redundant: (!is_allowed).then_some(redundant),
        })
    }
}

impl Rule for PreferOnPush {
    fn check_typescript(&self, context: &mut TypeScriptContext<'_>) {
        let tree = context.tree();
        let strategy = |property| tree.child(tree.child(property, "value")?, "property");
        for strategy in tree.select(&self.opt_out).filter_map(strategy) {
            context.report(
                tree.span(strategy),
                "Components should not opt out of the default `ChangeDetectionStrategy.OnPush` \
                 change detection strategy",
            );
        }
        let redundant = self.redundant.iter().flat_map(|selector| tree.select(selector));
        for strategy in redundant.filter_map(strategy) {
            context.report(
                tree.span(strategy),
                "`changeDetection: ChangeDetectionStrategy.OnPush` is redundant because \
                 `ChangeDetectionStrategy.OnPush` is the default change detection strategy",
            );
        }
    }
}

#[derive(Debug)]
pub(crate) struct PreferStandalone {
    allows_explicit: bool,
}

impl PreferStandalone {
    pub(crate) fn new(options: &Options) -> Result<Self, String> {
        known_options(options, &["allowExplicitStandalone"])?;
        Ok(Self { allows_explicit: flag(options, "allowExplicitStandalone", true)? })
    }
}

impl Rule for PreferStandalone {
    fn check_typescript(&self, context: &mut TypeScriptContext<'_>) {
        let tree = context.tree();
        for decorator in tree.class_decorators(&["Component", "Directive", "Pipe"]) {
            let Some(standalone) = decorator.property("standalone") else { continue };
            let Some(property) = tree.parent(standalone) else { continue };
            let is_true = tree.value(standalone, "value") == Some(&Value::Boolean(true));
            if !is_true {
                context.report(
                    tree.span(property),
                    "Components, Directives and Pipes should not opt out of standalone. Following \
                     this guide is highly recommended: \
                     https://angular.dev/reference/migrations/standalone",
                );
            } else if !self.allows_explicit {
                context.report(
                    tree.span(property),
                    "`standalone: true` is redundant because `standalone: true` is the default",
                );
            }
        }
    }
}

#[derive(Debug)]
pub(crate) struct UsePipeTransformInterface;

impl Rule for UsePipeTransformInterface {
    fn check_typescript(&self, context: &mut TypeScriptContext<'_>) {
        let tree = context.tree();
        for decorator in tree.class_decorators(&["Pipe"]) {
            let class = decorator.class;
            if tree.interfaces(class).all(|name| name != "PipeTransform") {
                let named = tree.child(class, "id").unwrap_or(class);
                // Its parameters are `any`: every method has the type of its `transform`
                let fix = (!tree.public_method(class, "transform").is_empty())
                    .then(|| add_interface(context, class, "PipeTransform", true))
                    .flatten();
                context.report_with(
                    tree.span(named),
                    "Pipes should implement `PipeTransform` interface".to_owned(),
                    fix.map(Remedy::Fix),
                );
            }
        }
    }
}
