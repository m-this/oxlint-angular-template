use super::super::{
    selector::{Language, Selector},
    syntax_tree::{Tree, TreeId},
};
use crate::{Rule, TypeScriptContext};

const CLASSES: [&str; 6] = ["Component", "Directive", "Injectable", "NgModule", "Pipe", "Service"];

/// Each method Angular calls is the name of its interface after `ng`.
const INTERFACES: [&str; 9] = [
    "AfterContentChecked",
    "AfterContentInit",
    "AfterViewChecked",
    "AfterViewInit",
    "DoBootstrap",
    "DoCheck",
    "OnChanges",
    "OnDestroy",
    "OnInit",
];

fn interface_of(method: &str) -> Option<&str> {
    method.strip_prefix("ng").filter(|name| INTERFACES.contains(name))
}

fn is_called(decorator: &str, interface: &str) -> bool {
    match decorator {
        "Component" | "Directive" => interface != "DoBootstrap",
        "NgModule" => interface == "DoBootstrap",
        _ => interface == "OnDestroy",
    }
}

/// The name of a method, unless it has to be computed.
fn method_name(tree: &Tree, method: TreeId) -> Option<&str> {
    let key = tree.child(method, "key")?;
    match tree.kind(key) {
        "Literal" => tree.text(key, "value"),
        _ => tree.identifier(key).filter(|_| !tree.flag(method, "computed")),
    }
}

#[derive(Debug)]
pub(crate) struct ContextualLifecycle;

impl Rule for ContextualLifecycle {
    fn check_typescript(&self, context: &mut TypeScriptContext<'_>) {
        let tree = context.tree();
        for decorator in tree.class_decorators(&CLASSES) {
            let Some(body) = tree.child(decorator.class, "body") else { continue };
            for member in tree.children(body, "body") {
                if tree.kind(member) == "MethodDefinition"
                    && let Some(method) = method_name(tree, member)
                    && let Some(interface) = interface_of(method)
                    && let Some(key) = tree.child(member, "key")
                    && !is_called(decorator.name, interface)
                {
                    let class = decorator.name;
                    context.report(
                        tree.span(key),
                        format!(
                            "Angular will not invoke the `{method}` lifecycle method within \
                             `@{class}()` classes"
                        ),
                    );
                }
            }
        }
    }
}

#[derive(Debug)]
pub(crate) struct NoEmptyLifecycleMethod {
    method: Selector,
}

impl NoEmptyLifecycleMethod {
    pub(crate) fn new() -> Result<Self, String> {
        let classes = CLASSES.join("|");
        let methods = format!("/^ng({})$/", INTERFACES.join("|"));
        let method = format!(
            "ClassDeclaration:has(Decorator[expression.callee.name=/^({classes})$/]) > ClassBody > \
             MethodDefinition:matches([key.name={methods}][computed=false], [key.value={methods}], \
             [key.quasis.0.value.raw={methods}])[value.body.body.length=0]"
        );
        Ok(Self { method: Selector::parse(&method, Language::TypeScript)? })
    }
}

impl Rule for NoEmptyLifecycleMethod {
    fn check_typescript(&self, context: &mut TypeScriptContext<'_>) {
        let tree = context.tree();
        for method in tree.select(&self.method) {
            context.report(tree.span(method), "Lifecycle methods should not be empty");
        }
    }
}

#[derive(Debug)]
pub(crate) struct UseLifecycleInterface;

impl Rule for UseLifecycleInterface {
    fn check_typescript(&self, context: &mut TypeScriptContext<'_>) {
        let tree = context.tree();
        for method in tree.nodes_of("MethodDefinition") {
            let Some(key) = tree.child(method, "key") else { continue };
            let name = tree.text(key, "name").unwrap_or_default();
            let Some(interface) = interface_of(name) else { continue };
            // An `override` leaves it to the class it extends
            let class = tree.ancestor(method, 2).filter(|_| !tree.flag(method, "override"));
            let Some(class) = class else { continue };
            let mut decorators = tree.children(class, "decorators");
            let is_of_angular = decorators
                .any(|it| tree.decorator_name(it).is_some_and(|name| CLASSES.contains(&name)));
            if is_of_angular && tree.interfaces(class).all(|it| it != interface) {
                context.report(
                    tree.span(key),
                    format!(
                        "Lifecycle interface '{interface}' should be implemented for method \
                         '{name}'. (https://angular.dev/style-guide#use-lifecycle-hook-interfaces)"
                    ),
                );
            }
        }
    }
}
