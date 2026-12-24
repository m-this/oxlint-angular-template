use super::super::{
    selector::{Language, Selector},
    syntax_tree::{Tree, TreeId},
};
use crate::{Rule, TypeScriptContext};

#[derive(Debug)]
pub(crate) struct PreferInject {
    constructor: Selector,
}

impl PreferInject {
    pub(crate) fn new() -> Result<Self, String> {
        let constructor = "ClassDeclaration:has(Decorator[expression.callee.name=\
                           /^(Component|Directive|Injectable|Pipe|Service)$/]) > ClassBody > \
                           MethodDefinition[kind='constructor']";
        Ok(Self { constructor: Selector::parse(constructor, Language::TypeScript)? })
    }
}

impl Rule for PreferInject {
    fn check_typescript(&self, context: &mut TypeScriptContext<'_>) {
        let tree = context.tree();
        for constructor in tree.select(&self.constructor) {
            let Some(function) = tree.child(constructor, "value") else { continue };
            for parameter in tree.children(function, "params") {
                if is_injected(tree, parameter) {
                    context.report(
                        tree.span(parameter),
                        "Prefer using the inject() function over constructor parameter injection. \
                         Use Angular's migration schematic to automatically refactor: \
                         ng generate @angular/core:inject",
                    );
                }
            }
        }
    }
}

fn is_injected(tree: &Tree, parameter: TreeId) -> bool {
    let is_property = tree.kind(parameter) == "TSParameterProperty";
    let is_decorated = tree.children(parameter, "decorators").any(|decorator| {
        let name = tree.decorator_name(decorator).unwrap_or_default();
        matches!(name, "Inject" | "Optional" | "Self" | "SkipSelf" | "Host")
    });
    let annotation = tree.child(parameter, "typeAnnotation");
    let kind = annotation.and_then(|it| tree.child(it, "typeAnnotation")).map(|it| tree.kind(it));
    let is_a_class = kind.is_some_and(|kind| {
        !matches!(
            kind,
            "TSStringKeyword"
                | "TSNumberKeyword"
                | "TSBooleanKeyword"
                | "TSBigIntKeyword"
                | "TSSymbolKeyword"
                | "TSAnyKeyword"
                | "TSUnknownKeyword"
        )
    });
    is_property || is_decorated || is_a_class
}
