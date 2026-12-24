//! What the rules of angular-eslint read of a class and of its decorators.

use super::super::{
    estree,
    syntax_tree::{Tree, TreeId, Value},
};

pub(super) const COMPONENT_OR_DIRECTIVE: &str =
    "ClassDeclaration > Decorator[expression.callee.name=/^(Component|Directive)$/]";
pub(super) const INPUT: &str = "Decorator[expression.callee.name='Input']";
pub(super) const OUTPUT: &str = "Decorator[expression.callee.name='Output']";
pub(super) const TEXT: &str = ":matches(Literal, TemplateElement)";

/// The value of `alias` in the options of an input or an output.
pub(super) fn alias() -> String {
    format!("ObjectExpression > Property[key.name='alias'] {TEXT}")
}

/// A property of the metadata of a class, however its name is written.
pub(super) fn metadata_property(name: &str) -> String {
    format!(
        "Property:matches([key.name={name}][computed=false], [key.value={name}], \
         [key.quasis.0.value.raw={name}])"
    )
}

/// The texts in the list `inputs` or `outputs` of the metadata.
pub(super) fn metadata_names(property: &str) -> String {
    let property = metadata_property(property);
    format!("{COMPONENT_OR_DIRECTIVE} {property} > ArrayExpression {TEXT}")
}

pub(super) fn output_aliases() -> String {
    let alias = alias();
    format!(
        ":matches(PropertyDefinition, MethodDefinition[kind='get']) {OUTPUT} {TEXT}, \
         PropertyDefinition > CallExpression[callee.name='output'] > {alias}"
    )
}

impl Tree {
    pub(super) fn nodes_of<'t>(&'t self, kind: &'t str) -> impl Iterator<Item = TreeId> + 't {
        (0..self.nodes.len()).filter(move |id| self.kind(*id) == kind)
    }

    /// The decorators with one of these names that are called on a class declaration.
    pub(super) fn class_decorators<'t>(
        &'t self,
        names: &'t [&'t str],
    ) -> impl Iterator<Item = Decorator<'t>> + 't {
        self.nodes_of("Decorator").filter_map(|id| {
            let class = self.parent(id).filter(|it| self.kind(*it) == "ClassDeclaration")?;
            let name = self.callee_name(self.child(id, "expression")?)?;
            names.contains(&name).then_some(Decorator { tree: self, id, class, name })
        })
    }

    /// The name of a decorator, called or not.
    pub(super) fn decorator_name(&self, id: TreeId) -> Option<&str> {
        let expression = self.child(id, "expression")?;
        self.identifier(expression).or_else(|| self.callee_name(expression))
    }

    pub(super) fn callee_name(&self, call: TreeId) -> Option<&str> {
        if self.kind(call) != "CallExpression" {
            return None;
        }
        self.identifier(self.child(call, "callee")?)
    }

    /// The names of the interfaces a class implements, without what is before a `.`.
    pub(super) fn interfaces(&self, class: TreeId) -> impl Iterator<Item = &str> {
        self.children(class, "implements").filter_map(|implements| {
            let expression = self.child(implements, "expression")?;
            self.identifier(expression)
                .or_else(|| self.identifier(self.child(expression, "property")?))
        })
    }

    pub(super) fn is_in_host_directives(&self, id: Option<TreeId>) -> bool {
        let key = id.filter(|it| self.kind(*it) == "Property").and_then(|it| self.child(it, "key"));
        let name = key.and_then(|key| self.identifier(key).or_else(|| self.text(key, "value")));
        name == Some("hostDirectives")
    }

    pub(super) fn ancestor(&self, id: TreeId, levels: usize) -> Option<TreeId> {
        std::iter::successors(Some(id), |id| self.parent(*id)).nth(levels)
    }

    /// What is written in an `Identifier`, a `Literal`, a `TemplateElement` or a
    /// `TemplateLiteral`.
    pub(super) fn written(&self, id: TreeId) -> String {
        match self.kind(id) {
            "TemplateElement" => match self.value(id, "value") {
                Some(Value::Fields(fields)) => match estree::field(fields, "raw") {
                    Some(Value::Text(raw)) => raw.clone(),
                    _ => String::new(),
                },
                _ => String::new(),
            },
            "TemplateLiteral" => self
                .children(id, "quasis")
                .next()
                .map_or_else(String::new, |first| self.written(first)),
            "Literal" => match self.value(id, "value") {
                Some(Value::Text(text) | Value::Written(text)) => text.clone(),
                Some(Value::Number(number)) => number.to_string(),
                Some(Value::Boolean(flag)) => flag.to_string(),
                _ => self.text(id, "raw").unwrap_or_default().to_owned(),
            },
            _ => self.text(id, "name").unwrap_or_default().to_owned(),
        }
    }
}

/// A decorator that is called on a class declaration.
#[derive(Clone, Copy, Debug)]
pub(super) struct Decorator<'t> {
    tree: &'t Tree,
    pub(super) id: TreeId,
    pub(super) class: TreeId,
    pub(super) name: &'t str,
}

impl Decorator<'_> {
    /// The value of a property of the object it is called with.
    pub(super) fn property(&self, name: &str) -> Option<TreeId> {
        let tree = self.tree;
        let call = tree.child(self.id, "expression")?;
        let metadata = tree.children(call, "arguments").next()?;
        let mut properties = tree
            .children(metadata, "properties")
            .filter(|property| tree.kind(*property) == "Property");
        let property = properties
            .find(|it| tree.child(*it, "key").and_then(|key| tree.identifier(key)) == Some(name))?;
        tree.child(property, "value")
    }
}

/// `"a", "b" or "c"`.
pub(super) fn readable(items: &[String]) -> String {
    match items {
        [] => " or \"undefined\"".to_owned(),
        [item] => format!("\"{item}\""),
        [items @ .., last] => {
            let items = items.iter().map(|item| format!("\"{item}\"")).collect::<Vec<_>>();
            format!("{} or \"{last}\"", items.join(", "))
        }
    }
}
