//! The fix for a class that lacks an interface of Angular.

use oxlint_angular_template_syntax::Span;

use super::super::syntax_tree::{Tree, TreeId};
use crate::{Edit, Fix, TypeScriptContext};

const MODULE: &str = "@angular/core";

/// Adds an interface to a class, and its import. `None` where angular-eslint's fix would not
/// compile.
pub(super) fn add_interface(
    context: &TypeScriptContext<'_>,
    class: TreeId,
    interface: &str,
    takes_type_import: bool,
) -> Option<Fix> {
    let tree = context.tree();
    let mut edits = add_import(context.source, tree, interface, takes_type_import)?;
    edits.push(add_implements(context.source, tree, class, interface)?);
    edits.sort_unstable_by_key(|edit| edit.span.start);
    Some(Fix(edits))
}

fn add_implements(source: &str, tree: &Tree, class: TreeId, interface: &str) -> Option<Edit> {
    let (before, text) = if let Some(last) = tree.children(class, "implements").last() {
        (last, format!(", {interface}"))
    } else {
        let name = tree.child(class, "id")?;
        let before = tree.child(class, "superClass").or(tree.child(class, "typeParameters"));
        (before.unwrap_or(name), format!(" implements {interface}"))
    };
    let at = tree.span(before).end;
    // Not between a superclass and its type arguments or its `)`
    let is_last = source.get(at as usize..)?.trim_start().starts_with('{');
    is_last.then(|| Edit::new(Span::empty(at), text))
}

/// Nothing when the interface is imported. `None` when its name may be for something else.
fn add_import(
    source: &str,
    tree: &Tree,
    interface: &str,
    takes_type_import: bool,
) -> Option<Vec<Edit>> {
    let imports = tree.children(0, "body").filter(|it| {
        let module = tree.child(*it, "source").and_then(|module| tree.text(module, "value"));
        tree.kind(*it) == "ImportDeclaration" && module == Some(MODULE)
    });
    let imports = imports.collect::<Vec<_>>();
    let mut specifiers = imports.iter().flat_map(|it| tree.children(*it, "specifiers"));
    let imported = specifiers
        .find(|it| tree.child(*it, "imported").is_some_and(|name| tree.written(name) == interface));
    let is_other = |name: TreeId| {
        tree.identifier(name) == Some(interface)
            && tree.parent(name).is_some_and(|parent| {
                Some(parent) != imported
                    && !matches!(
                        tree.kind(parent),
                        "MemberExpression"
                            | "TSClassImplements"
                            | "TSInterfaceHeritage"
                            | "TSQualifiedName"
                            | "TSTypeReference"
                    )
            })
    };
    if tree.nodes_of("Identifier").any(is_other) {
        return None;
    }
    if let Some(imported) = imported {
        let local = tree.child(imported, "local").and_then(|local| tree.identifier(local));
        return (local == Some(interface)).then(Vec::new);
    }
    let last = imports
        .iter()
        .filter(|it| takes_type_import || tree.text(**it, "importKind") != Some("type"))
        .filter_map(|it| tree.children(*it, "specifiers").last())
        .rfind(|it| tree.kind(*it) != "ImportNamespaceSpecifier");
    let edit = match last {
        Some(last) if tree.kind(last) == "ImportSpecifier" => {
            Edit::new(Span::empty(tree.span(last).end), format!(", {interface}"))
        }
        // Angular has no default export
        Some(_) => return None,
        None if source.starts_with("#!") => return None,
        None => {
            let start = if source.starts_with('\u{feff}') { 3 } else { 0 };
            Edit::new(Span::empty(start), format!("import {{ {interface} }} from '{MODULE}';\n"))
        }
    };
    Some(vec![edit])
}

impl Tree {
    /// The functions of a public method, one for each of its signatures. Empty when an interface
    /// could not have it.
    pub(super) fn public_method(&self, class: TreeId, name: &str) -> Vec<TreeId> {
        let Some(body) = self.child(class, "body") else { return Vec::new() };
        let members = self
            .children(body, "body")
            .filter(|it| self.child(*it, "key").and_then(|key| self.identifier(key)) == Some(name));
        let functions = members.map(|member| {
            let is_public =
                !["computed", "optional", "static"].iter().any(|flag| self.flag(member, flag))
                    && matches!(self.text(member, "accessibility"), None | Some("public"))
                    && matches!(self.text(member, "kind"), None | Some("method"))
                    && self.child(member, "typeAnnotation").is_none();
            self.child(member, "value").filter(|value| {
                is_public
                    && matches!(
                        self.kind(*value),
                        "ArrowFunctionExpression"
                            | "FunctionExpression"
                            | "TSEmptyBodyFunctionExpression"
                    )
            })
        });
        functions.collect::<Option<_>>().unwrap_or_default()
    }
}
