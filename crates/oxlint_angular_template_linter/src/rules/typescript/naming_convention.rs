use std::{cmp::Reverse, collections::BTreeSet};

use oxc_syntax::identifier::is_identifier_name;
use regex::Regex;
use serde_json::Value;

use super::super::{
    Options,
    directive_names::compile,
    flag, known_options, names,
    syntax_tree::{Tree, TreeId},
    text,
};
use crate::{Rule, TypeScriptContext};

mod format;
mod options;

use format::Format;
use options::Modifiers;

/// What a name is for: a bit for each, so that a configuration can be for several.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Subjects(u32);

impl Subjects {
    const VARIABLE: Self = Self(1);
    const FUNCTION: Self = Self(1 << 1);
    const PARAMETER: Self = Self(1 << 2);
    const PARAMETER_PROPERTY: Self = Self(1 << 3);
    const CLASSIC_ACCESSOR: Self = Self(1 << 4);
    const ENUM_MEMBER: Self = Self(1 << 5);
    const CLASS_METHOD: Self = Self(1 << 6);
    const OBJECT_LITERAL_METHOD: Self = Self(1 << 7);
    const TYPE_METHOD: Self = Self(1 << 8);
    const CLASS_PROPERTY: Self = Self(1 << 9);
    const OBJECT_LITERAL_PROPERTY: Self = Self(1 << 10);
    const TYPE_PROPERTY: Self = Self(1 << 11);
    const AUTO_ACCESSOR: Self = Self(1 << 12);
    const CLASS: Self = Self(1 << 13);
    const INTERFACE: Self = Self(1 << 14);
    const TYPE_ALIAS: Self = Self(1 << 15);
    const ENUM: Self = Self(1 << 16);
    const TYPE_PARAMETER: Self = Self(1 << 17);
    const IMPORT: Self = Self(1 << 18);

    const VARIABLE_LIKE: Self = Self(0b111);
    const MEMBER_LIKE: Self = Self(0b1_1111_1111_1000);
    const TYPE_LIKE: Self = Self(0b11_1110_0000_0000_0000);
    const METHOD: Self = Self(1 << 6 | 1 << 7 | 1 << 8);
    const PROPERTY: Self = Self(1 << 9 | 1 << 10 | 1 << 11);
    const ACCESSOR: Self = Self(1 << 4 | 1 << 12);
    /// Every one, which the configuration calls `default`.
    const DEFAULT: Self = Self(u32::MAX);

    fn include(self, subject: Self) -> bool {
        self.0 & subject.0 != 0
    }

    /// The order configurations are looked at: the most precise first.
    fn precedence(self) -> (u8, Reverse<u32>) {
        let rank = match self {
            Self::DEFAULT => 3,
            Self::METHOD | Self::PROPERTY => 1,
            _ if self.0.count_ones() > 1 => 2,
            _ => 0,
        };
        (rank, Reverse(self.0))
    }

    /// The name of a single one in messages.
    fn title(self) -> &'static str {
        match self {
            Self::VARIABLE => "Variable",
            Self::FUNCTION => "Function",
            Self::PARAMETER => "Parameter",
            Self::PARAMETER_PROPERTY => "Parameter Property",
            Self::CLASSIC_ACCESSOR => "Classic Accessor",
            Self::ENUM_MEMBER => "Enum Member",
            Self::CLASS_METHOD => "Class Method",
            Self::OBJECT_LITERAL_METHOD => "Object Literal Method",
            Self::TYPE_METHOD => "Type Method",
            Self::CLASS_PROPERTY => "Class Property",
            Self::OBJECT_LITERAL_PROPERTY => "Object Literal Property",
            Self::TYPE_PROPERTY => "Type Property",
            Self::AUTO_ACCESSOR => "Auto Accessor",
            Self::CLASS => "Class",
            Self::INTERFACE => "Interface",
            Self::TYPE_ALIAS => "Type Alias",
            Self::ENUM => "Enum",
            Self::TYPE_PARAMETER => "Type Parameter",
            _ => "Import",
        }
    }
}

/// The rule of typescript-eslint, without what needs the types of the code or its unused variables.
#[derive(Debug)]
pub(crate) struct NamingConvention {
    /// From the one looked at first.
    conventions: Vec<Convention>,
}

/// What some names must be.
#[derive(Clone, Debug)]
struct Convention {
    subjects: Subjects,
    modifiers: Modifiers,
    filter: Option<Match>,
    leading: Option<Underscore>,
    trailing: Option<Underscore>,
    prefixes: Vec<String>,
    suffixes: Vec<String>,
    custom: Option<Match>,
    formats: Vec<Format>,
}

/// A regular expression names must match, or must not.
#[derive(Clone, Debug)]
struct Match {
    regex: Regex,
    is_wanted: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Underscore {
    Forbid,
    Allow,
    Require,
    RequireDouble,
    AllowDouble,
    AllowSingleOrDouble,
}

impl Match {
    fn accepts(&self, name: &str) -> bool {
        self.regex.is_match(name) == self.is_wanted
    }
}

/// A name in the code, and what it is for.
struct Name<'t> {
    text: &'t str,
    subject: Subjects,
    modifiers: Modifiers,
}

impl Convention {
    fn applies(&self, name: &Name<'_>) -> bool {
        self.subjects.include(name.subject)
            && self.filter.as_ref().is_none_or(|filter| filter.accepts(name.text))
            && name.modifiers.contain(self.modifiers)
    }

    /// What is wrong with a name this convention is for.
    fn check(&self, name: &Name<'_>) -> Result<(), String> {
        let written = format!("{} name `{}`", name.subject.title(), name.text);
        let mut rest = name.text;
        if let Some(option) = self.leading {
            let trim = |rest: &str, underscore| str::strip_prefix(rest, underscore).map(str::len);
            let length =
                option.check(rest, "leading", trim).map_err(|it| format!("{written} {it}"))?;
            rest = rest.get(rest.len() - length..).unwrap_or_default();
        }
        if let Some(option) = self.trailing {
            let trim = |rest: &str, underscore| str::strip_suffix(rest, underscore).map(str::len);
            let length =
                option.check(rest, "trailing", trim).map_err(|it| format!("{written} {it}"))?;
            rest = rest.get(..length).unwrap_or_default();
        }
        let missing = |position: &str, affixes: &[String]| {
            let affixes = affixes.join(", ");
            format!("{written} must have one of the following {position}es: {affixes}")
        };
        if !self.prefixes.is_empty() {
            let trimmed =
                self.prefixes.iter().find_map(|prefix| rest.strip_prefix(prefix.as_str()));
            rest = trimmed.ok_or_else(|| missing("prefix", &self.prefixes))?;
        }
        if !self.suffixes.is_empty() {
            let trimmed =
                self.suffixes.iter().find_map(|suffix| rest.strip_suffix(suffix.as_str()));
            rest = trimmed.ok_or_else(|| missing("suffix", &self.suffixes))?;
        }
        if let Some(custom) = self.custom.as_ref().filter(|custom| !custom.accepts(rest)) {
            let verb = if custom.is_wanted { "match" } else { "not match" };
            let regex = custom.regex.as_str();
            return Err(format!("{written} must {verb} the RegExp: /{regex}/u"));
        }
        let is_quoted = name.modifiers.contain(Modifiers::REQUIRES_QUOTES);
        let is_accepted = !is_quoted && self.formats.iter().any(|format| format.accepts(rest));
        if self.formats.is_empty() || is_accepted {
            return Ok(());
        }
        let trimmed =
            if rest == name.text { String::new() } else { format!(" trimmed as `{rest}`") };
        let formats = self.formats.iter().map(|format| format.name()).collect::<Vec<_>>();
        let formats = formats.join(", ");
        Err(format!("{written}{trimmed} must match one of the following formats: {formats}"))
    }
}

impl Underscore {
    /// The length of `name` without its underscores on one side, which `trim` removes.
    fn check(
        self,
        name: &str,
        side: &str,
        trim: impl Fn(&str, &'static str) -> Option<usize>,
    ) -> Result<usize, String> {
        let (single, double) = (trim(name, "_"), trim(name, "__"));
        let missing = |count| format!("must have {count} {side} underscore(s).");
        match self {
            Self::Forbid if single.is_some() => Err(format!("must not have a {side} underscore.")),
            Self::Forbid => Ok(name.len()),
            Self::Allow => Ok(single.unwrap_or(name.len())),
            Self::AllowDouble => Ok(double.unwrap_or(name.len())),
            Self::AllowSingleOrDouble => Ok(double.or(single).unwrap_or(name.len())),
            Self::Require => single.ok_or_else(|| missing("one")),
            Self::RequireDouble => double.ok_or_else(|| missing("two")),
        }
    }
}

impl Rule for NamingConvention {
    fn check_typescript(&self, context: &mut TypeScriptContext<'_>) {
        let tree = context.tree();
        let names = Names { tree, exported: exported_names(tree) };
        for id in 0..tree.nodes.len() {
            names.visit(id, &mut |node, subject, modifiers| {
                let text = if tree.kind(node) == "Literal" {
                    tree.written(node)
                } else {
                    tree.text(node, "name").unwrap_or_default().to_owned()
                };
                let name = Name { text: &text, subject, modifiers };
                let convention = self.conventions.iter().find(|it| it.applies(&name));
                if let Some(Err(message)) = convention.map(|convention| convention.check(&name)) {
                    context.report(tree.span(node), message);
                }
            });
        }
    }
}

/// Finds the names of a file.
struct Names<'t> {
    tree: &'t Tree,
    /// What the file exports by its name, away from its declaration.
    exported: BTreeSet<&'t str>,
}

fn exported_names(tree: &Tree) -> BTreeSet<&str> {
    let specifiers = tree.nodes_of("ExportSpecifier").filter_map(|id| {
        let is_from_here = tree.child(tree.parent(id)?, "source").is_none();
        tree.identifier(tree.child(id, "local")?).filter(|_| is_from_here)
    });
    let defaults = tree
        .nodes_of("ExportDefaultDeclaration")
        .filter_map(|id| tree.identifier(tree.child(id, "declaration")?));
    specifiers.chain(defaults).collect()
}

/// Called with each name, what it is for and its modifiers.
type Visit<'v> = dyn FnMut(TreeId, Subjects, Modifiers) + 'v;

impl Names<'_> {
    fn visit(&self, id: TreeId, visit: &mut Visit<'_>) {
        let tree = self.tree;
        let child = |name| tree.child(id, name);
        match tree.kind(id) {
            "FunctionDeclaration" | "TSDeclareFunction" | "FunctionExpression" => {
                self.visit_function(id, visit);
                self.visit_parameters(id, visit);
            }
            "TSEmptyBodyFunctionExpression" | "ArrowFunctionExpression" => {
                self.visit_parameters(id, visit);
            }
            "ImportDefaultSpecifier" | "ImportNamespaceSpecifier" | "ImportSpecifier" => {
                self.visit_import(id, visit);
            }
            "VariableDeclarator" => self.visit_variable(id, visit),
            "TSParameterProperty" => {
                let modifiers = self.member_modifiers(id);
                for name in child("parameter").into_iter().flat_map(|it| tree.bound_names(it)) {
                    visit(name, Subjects::PARAMETER_PROPERTY, modifiers);
                }
            }
            "TSEnumMember" => {
                if let Some(name) = child("id") {
                    visit(name, Subjects::ENUM_MEMBER, self.quoting(name));
                }
            }
            "TSTypeParameter" => {
                let parent = tree.parent(id).map(|parent| tree.kind(parent));
                if let Some(name) =
                    child("name").filter(|_| parent == Some("TSTypeParameterDeclaration"))
                {
                    visit(name, Subjects::TYPE_PARAMETER, Modifiers::NONE);
                }
            }
            "ClassDeclaration" | "ClassExpression" => self.visit_type(id, Subjects::CLASS, visit),
            "TSEnumDeclaration" => self.visit_type(id, Subjects::ENUM, visit),
            "TSInterfaceDeclaration" => self.visit_type(id, Subjects::INTERFACE, visit),
            "TSTypeAliasDeclaration" => self.visit_type(id, Subjects::TYPE_ALIAS, visit),
            _ => self.visit_member(id, visit),
        }
    }

    fn visit_function(&self, id: TreeId, visit: &mut Visit<'_>) {
        let tree = self.tree;
        let Some(name) = tree.child(id, "id") else { return };
        // The name of an expression is only in its own scope
        let is_global = tree.kind(id) != "FunctionExpression" && self.is_global(id);
        let modifiers = Modifiers::NONE
            .with(is_global, Modifiers::GLOBAL)
            .with(self.is_exported(id, name, is_global), Modifiers::EXPORTED)
            .with(tree.flag(id, "async"), Modifiers::ASYNC);
        visit(name, Subjects::FUNCTION, modifiers);
    }

    fn visit_parameters(&self, function: TreeId, visit: &mut Visit<'_>) {
        let tree = self.tree;
        let parameters = tree.children(function, "params");
        for parameter in parameters.filter(|it| tree.kind(*it) != "TSParameterProperty") {
            for name in tree.bound_names(parameter) {
                let modifiers =
                    Modifiers::NONE.with(self.is_destructured(name), Modifiers::DESTRUCTURED);
                visit(name, Subjects::PARAMETER, modifiers);
            }
        }
    }

    fn visit_import(&self, id: TreeId, visit: &mut Visit<'_>) {
        let tree = self.tree;
        let imported = tree.child(id, "imported");
        let modifiers = match (tree.kind(id), imported.and_then(|it| tree.identifier(it))) {
            ("ImportNamespaceSpecifier", _) => Modifiers::NAMESPACE,
            // The name is that of the other file
            (_, Some(name)) if name != "default" => return,
            _ => Modifiers::DEFAULT,
        };
        if let Some(local) = tree.child(id, "local") {
            visit(local, Subjects::IMPORT, modifiers);
        }
    }

    fn visit_variable(&self, id: TreeId, visit: &mut Visit<'_>) {
        let tree = self.tree;
        let (Some(declaration), Some(target)) = (tree.parent(id), tree.child(id, "id")) else {
            return;
        };
        let is_global = self.is_global(id);
        let is_async = tree.child(id, "init").is_some_and(|init| tree.flag(init, "async"));
        for name in tree.bound_names(target) {
            let modifiers = Modifiers::NONE
                .with(tree.text(declaration, "kind") == Some("const"), Modifiers::CONST)
                .with(is_global, Modifiers::GLOBAL)
                .with(self.is_destructured(name), Modifiers::DESTRUCTURED)
                .with(self.is_exported(declaration, name, is_global), Modifiers::EXPORTED)
                .with(is_async && name == target, Modifiers::ASYNC);
            visit(name, Subjects::VARIABLE, modifiers);
        }
    }

    fn visit_type(&self, id: TreeId, subject: Subjects, visit: &mut Visit<'_>) {
        let tree = self.tree;
        let Some(name) = tree.child(id, "id") else { return };
        // As typescript-eslint, which looks for the name in the scope of the parameters
        let has_scope = matches!(subject, Subjects::INTERFACE | Subjects::TYPE_ALIAS)
            && tree.child(id, "typeParameters").is_some();
        let is_exported = self.is_exported(id, name, !has_scope && self.is_global(id));
        let modifiers = Modifiers::NONE
            .with(subject == Subjects::CLASS && tree.flag(id, "abstract"), Modifiers::ABSTRACT)
            .with(is_exported, Modifiers::EXPORTED);
        visit(name, subject, modifiers);
    }

    /// The members of classes, of objects and of types.
    fn visit_member(&self, id: TreeId, visit: &mut Visit<'_>) {
        let tree = self.tree;
        let kind = tree.kind(id);
        let is_auto_accessor = matches!(kind, "AccessorProperty" | "TSAbstractAccessorProperty");
        if tree.flag(id, "computed") && !is_auto_accessor {
            return;
        }
        let value = tree.child(id, "value");
        let is_function = value.is_some_and(|value| {
            matches!(
                tree.kind(value),
                "ArrowFunctionExpression" | "FunctionExpression" | "TSEmptyBodyFunctionExpression"
            )
        });
        let accessor = matches!(tree.text(id, "kind"), Some("get" | "set"));
        let subject = match kind {
            "PropertyDefinition" | "TSAbstractPropertyDefinition" if is_function => {
                Subjects::CLASS_METHOD
            }
            "PropertyDefinition" | "TSAbstractPropertyDefinition" => Subjects::CLASS_PROPERTY,
            "MethodDefinition" | "TSAbstractMethodDefinition" if accessor => {
                Subjects::CLASSIC_ACCESSOR
            }
            "MethodDefinition" | "TSAbstractMethodDefinition"
                if tree.text(id, "kind") == Some("method") =>
            {
                Subjects::CLASS_METHOD
            }
            "AccessorProperty" | "TSAbstractAccessorProperty" => Subjects::AUTO_ACCESSOR,
            "Property" if accessor => Subjects::CLASSIC_ACCESSOR,
            "Property" if is_function => Subjects::OBJECT_LITERAL_METHOD,
            "Property" if tree.parent(id).is_some_and(|it| tree.kind(it) == "ObjectPattern") => {
                return;
            }
            "Property" => Subjects::OBJECT_LITERAL_PROPERTY,
            "TSMethodSignature" => Subjects::TYPE_METHOD,
            "TSPropertySignature" => {
                let annotation = tree.child(id, "typeAnnotation");
                let annotation = annotation.and_then(|it| tree.child(it, "typeAnnotation"));
                if annotation.is_some_and(|it| tree.kind(it) == "TSFunctionType") {
                    Subjects::TYPE_METHOD
                } else {
                    Subjects::TYPE_PROPERTY
                }
            }
            _ => return,
        };
        let Some(key) = tree.child(id, "key") else { return };
        if !matches!(tree.kind(key), "Identifier" | "PrivateIdentifier" | "Literal") {
            return;
        }
        let is_method = matches!(subject, Subjects::CLASS_METHOD | Subjects::OBJECT_LITERAL_METHOD);
        let is_async = is_method && value.is_some_and(|value| tree.flag(value, "async"));
        let own = match kind {
            "Property" | "TSMethodSignature" => Modifiers::PUBLIC,
            "TSPropertySignature" => Modifiers::PUBLIC.with(
                subject == Subjects::TYPE_PROPERTY && tree.flag(id, "readonly"),
                Modifiers::READONLY,
            ),
            _ => self.member_modifiers(id),
        };
        let modifiers = own.with(true, self.quoting(key)).with(is_async, Modifiers::ASYNC);
        visit(key, subject, modifiers);
    }

    fn member_modifiers(&self, id: TreeId) -> Modifiers {
        let tree = self.tree;
        let is_private =
            tree.child(id, "key").is_some_and(|key| tree.kind(key) == "PrivateIdentifier");
        let access = match tree.text(id, "accessibility") {
            _ if is_private => Modifiers::HASH_PRIVATE,
            Some("private") => Modifiers::PRIVATE,
            Some("protected") => Modifiers::PROTECTED,
            _ => Modifiers::PUBLIC,
        };
        access
            .with(tree.flag(id, "static"), Modifiers::STATIC)
            .with(tree.flag(id, "readonly"), Modifiers::READONLY)
            .with(tree.flag(id, "override"), Modifiers::OVERRIDE)
            .with(tree.kind(id).starts_with("TSAbstract"), Modifiers::ABSTRACT)
    }

    fn quoting(&self, key: TreeId) -> Modifiers {
        let needs_quotes = !is_identifier_name(&self.tree.written(key));
        Modifiers::NONE.with(needs_quotes, Modifiers::REQUIRES_QUOTES)
    }

    /// Whether a name is written alone in `{ a }` or `{ a = 1 }`.
    fn is_destructured(&self, name: TreeId) -> bool {
        let tree = self.tree;
        let parent = tree.parent(name).and_then(|parent| match tree.kind(parent) {
            "AssignmentPattern" => tree.parent(parent),
            _ => Some(parent),
        });
        parent.is_some_and(|it| tree.kind(it) == "Property" && tree.flag(it, "shorthand"))
    }

    fn is_exported(&self, declaration: TreeId, name: TreeId, is_global: bool) -> bool {
        let tree = self.tree;
        let parent = tree.parent(declaration).map(|parent| tree.kind(parent));
        matches!(parent, Some("ExportDefaultDeclaration" | "ExportNamedDeclaration"))
            || (is_global && tree.identifier(name).is_some_and(|it| self.exported.contains(it)))
    }

    /// Whether nothing around `id` has its own variables.
    fn is_global(&self, id: TreeId) -> bool {
        let tree = self.tree;
        let mut around = std::iter::successors(tree.parent(id), |id| tree.parent(*id));
        around.all(|around| match tree.kind(around) {
            "Program"
            | "ExportNamedDeclaration"
            | "ExportDefaultDeclaration"
            | "IfStatement"
            | "LabeledStatement"
            | "WhileStatement"
            | "DoWhileStatement"
            | "VariableDeclarator"
            | "VariableDeclaration" => true,
            "ForStatement" | "ForInStatement" | "ForOfStatement" => {
                let head = tree.child(around, "init").or_else(|| tree.child(around, "left"));
                head.is_none_or(|head| {
                    tree.kind(head) != "VariableDeclaration"
                        || tree.text(head, "kind") == Some("var")
                })
            }
            kind => {
                kind.ends_with("Expression")
                    && !kind.contains("Function")
                    && kind != "ClassExpression"
            }
        })
    }
}

impl Tree {
    /// The identifiers a pattern declares.
    fn bound_names(&self, pattern: TreeId) -> Vec<TreeId> {
        let mut names = Vec::new();
        let mut patterns = vec![pattern];
        while let Some(pattern) = patterns.pop() {
            match self.kind(pattern) {
                "Identifier" => names.push(pattern),
                "AssignmentPattern" => patterns.extend(self.child(pattern, "left")),
                "RestElement" => patterns.extend(self.child(pattern, "argument")),
                "ArrayPattern" => patterns.extend(self.children(pattern, "elements")),
                "ObjectPattern" => patterns.extend(self.children(pattern, "properties")),
                "Property" => patterns.extend(self.child(pattern, "value")),
                _ => {}
            }
        }
        names
    }
}
