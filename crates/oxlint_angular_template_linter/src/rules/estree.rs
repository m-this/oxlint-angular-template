//! The tree typescript-eslint gives ESLint for a file, whose names selectors use.

use oxlint_angular_template_syntax::Span;

use super::syntax_tree::{Tree, TreeId, TreeNode, Value};

/// The kinds of node a TypeScript file may have, in order.
const KINDS: [&str; 144] = [
    "AccessorProperty",
    "ArrayExpression",
    "ArrayPattern",
    "ArrowFunctionExpression",
    "AssignmentExpression",
    "AssignmentPattern",
    "AwaitExpression",
    "BinaryExpression",
    "BlockStatement",
    "BreakStatement",
    "CallExpression",
    "CatchClause",
    "ChainExpression",
    "ClassBody",
    "ClassDeclaration",
    "ClassExpression",
    "ConditionalExpression",
    "ContinueStatement",
    "DebuggerStatement",
    "Decorator",
    "DoWhileStatement",
    "EmptyStatement",
    "ExportAllDeclaration",
    "ExportDefaultDeclaration",
    "ExportNamedDeclaration",
    "ExportSpecifier",
    "ExpressionStatement",
    "ForInStatement",
    "ForOfStatement",
    "ForStatement",
    "FunctionDeclaration",
    "FunctionExpression",
    "Identifier",
    "IfStatement",
    "ImportAttribute",
    "ImportDeclaration",
    "ImportDefaultSpecifier",
    "ImportExpression",
    "ImportNamespaceSpecifier",
    "ImportSpecifier",
    "LabeledStatement",
    "Literal",
    "LogicalExpression",
    "MemberExpression",
    "MetaProperty",
    "MethodDefinition",
    "NewExpression",
    "ObjectExpression",
    "ObjectPattern",
    "PrivateIdentifier",
    "Program",
    "Property",
    "PropertyDefinition",
    "RestElement",
    "ReturnStatement",
    "SequenceExpression",
    "SpreadElement",
    "StaticBlock",
    "Super",
    "SwitchCase",
    "SwitchStatement",
    "TSAbstractAccessorProperty",
    "TSAbstractMethodDefinition",
    "TSAbstractPropertyDefinition",
    "TSAnyKeyword",
    "TSArrayType",
    "TSAsExpression",
    "TSBigIntKeyword",
    "TSBooleanKeyword",
    "TSCallSignatureDeclaration",
    "TSClassImplements",
    "TSConditionalType",
    "TSConstructSignatureDeclaration",
    "TSConstructorType",
    "TSDeclareFunction",
    "TSEmptyBodyFunctionExpression",
    "TSEnumBody",
    "TSEnumDeclaration",
    "TSEnumMember",
    "TSExportAssignment",
    "TSExternalModuleReference",
    "TSFunctionType",
    "TSImportEqualsDeclaration",
    "TSImportType",
    "TSIndexSignature",
    "TSIndexedAccessType",
    "TSInferType",
    "TSInstantiationExpression",
    "TSInterfaceBody",
    "TSInterfaceDeclaration",
    "TSInterfaceHeritage",
    "TSIntersectionType",
    "TSIntrinsicKeyword",
    "TSLiteralType",
    "TSMappedType",
    "TSMethodSignature",
    "TSModuleBlock",
    "TSModuleDeclaration",
    "TSNamedTupleMember",
    "TSNamespaceExportDeclaration",
    "TSNeverKeyword",
    "TSNonNullExpression",
    "TSNullKeyword",
    "TSNumberKeyword",
    "TSObjectKeyword",
    "TSOptionalType",
    "TSParameterProperty",
    "TSPropertySignature",
    "TSQualifiedName",
    "TSRestType",
    "TSSatisfiesExpression",
    "TSStringKeyword",
    "TSSymbolKeyword",
    "TSTemplateLiteralType",
    "TSThisType",
    "TSTupleType",
    "TSTypeAliasDeclaration",
    "TSTypeAnnotation",
    "TSTypeAssertion",
    "TSTypeLiteral",
    "TSTypeOperator",
    "TSTypeParameter",
    "TSTypeParameterDeclaration",
    "TSTypeParameterInstantiation",
    "TSTypePredicate",
    "TSTypeQuery",
    "TSTypeReference",
    "TSUndefinedKeyword",
    "TSUnionType",
    "TSUnknownKeyword",
    "TSVoidKeyword",
    "TaggedTemplateExpression",
    "TemplateElement",
    "TemplateLiteral",
    "ThisExpression",
    "ThrowStatement",
    "TryStatement",
    "UnaryExpression",
    "UpdateExpression",
    "VariableDeclaration",
    "VariableDeclarator",
    "WhileStatement",
    "WithStatement",
    "YieldExpression",
];

/// What nodes may have, in order.
const NAMES: [&str; 110] = [
    "abstract",
    "accessibility",
    "alternate",
    "argument",
    "arguments",
    "asserts",
    "async",
    "attributes",
    "await",
    "bigint",
    "block",
    "body",
    "callee",
    "cases",
    "checkType",
    "computed",
    "consequent",
    "const",
    "constraint",
    "cooked",
    "declaration",
    "declarations",
    "declare",
    "decorators",
    "default",
    "definite",
    "delegate",
    "directive",
    "discriminant",
    "elementType",
    "elementTypes",
    "elements",
    "exportKind",
    "exported",
    "exprName",
    "expression",
    "expressions",
    "extends",
    "extendsType",
    "falseType",
    "finalizer",
    "flags",
    "generator",
    "global",
    "handler",
    "id",
    "implements",
    "importKind",
    "imported",
    "in",
    "indexType",
    "init",
    "initializer",
    "key",
    "kind",
    "label",
    "left",
    "literal",
    "local",
    "members",
    "meta",
    "method",
    "moduleReference",
    "name",
    "nameType",
    "object",
    "objectType",
    "operator",
    "optional",
    "options",
    "out",
    "override",
    "param",
    "parameter",
    "parameterName",
    "parameters",
    "params",
    "pattern",
    "phase",
    "postfix",
    "prefix",
    "properties",
    "property",
    "qualifier",
    "quasi",
    "quasis",
    "raw",
    "readonly",
    "regex",
    "returnType",
    "right",
    "shorthand",
    "source",
    "sourceType",
    "specifiers",
    "static",
    "superClass",
    "superTypeArguments",
    "tag",
    "tail",
    "test",
    "trueType",
    "typeAnnotation",
    "typeArguments",
    "typeName",
    "typeParameter",
    "typeParameters",
    "types",
    "update",
    "value",
];

/// The name of a kind of node. esquery does not look at case.
pub(super) fn kind(name: &str) -> Option<&'static str> {
    KINDS.into_iter().find(|kind| kind.eq_ignore_ascii_case(name))
}

pub(super) fn name(name: &str) -> Option<&'static str> {
    let index = NAMES.binary_search(&name).ok()?;
    NAMES.get(index).copied()
}

pub(super) fn field<'t>(fields: &'t [(&'static str, Value)], name: &str) -> Option<&'t Value> {
    fields.iter().find(|(key, _)| *key == name).map(|(_, value)| value)
}

/// What an object or an array of the JSON becomes once it ends.
enum Open {
    Node(TreeId),
    Fields(Vec<(&'static str, Value)>),
    List(Vec<Value>),
}

struct Reader<'j> {
    rest: &'j str,
    tree: Tree,
    /// From the outermost, each with the name of the value to come.
    open: Vec<(Open, Option<&'static str>)>,
}

impl Tree {
    /// Reads what `oxc_ast` writes: JSON without spaces, where `type` comes first in a node.
    ///
    /// It does not recurse, as code may be nested deeper than a stack allows.
    pub(crate) fn from_estree(json: &str) -> Self {
        let mut reader = Reader { rest: json, tree: Self::default(), open: Vec::new() };
        while reader.step().is_some() {}
        let mut tree = reader.tree;
        // Without the comments before the code, as in typescript-eslint
        let start = tree.children(0, "body").next().map(|first| tree.span(first).start);
        if let Some(TreeNode { span: Some(span), .. }) = tree.nodes.first_mut() {
            span.start = start.unwrap_or(span.end);
        }
        tree
    }
}

/// Gives a node the values JSON cannot have.
fn complete(node: &mut TreeNode) {
    if node.kind == "RestElement" {
        // typescript-eslint has none
        node.values.retain(|(name, _)| *name != "value");
    }
    if node.kind != "Literal" {
        return;
    }
    let text = |name| match field(&node.values, name) {
        Some(Value::Text(text)) => Some(text.clone()),
        _ => None,
    };
    let value = if let Some(number) = text("bigint") {
        number.parse().ok().map(Value::Number)
    } else if field(&node.values, "regex").is_some() {
        text("raw").map(Value::Written)
    } else {
        None
    };
    if let Some(value) = value {
        node.values.retain(|(name, _)| *name != "value");
        node.values.push(("value", value));
    }
}

impl<'j> Reader<'j> {
    /// Reads one token. `None` at the end.
    fn step(&mut self) -> Option<()> {
        match self.rest.bytes().next()? {
            b'{' => {
                self.skip(1);
                let kind =
                    self.rest.strip_prefix("\"type\":\"").and_then(|rest| rest.split_once('"'));
                let node = kind.and_then(|(kind, rest)| {
                    let index = KINDS.binary_search(&kind).ok()?;
                    Some((*KINDS.get(index)?, rest))
                });
                let open = if let Some((kind, rest)) = node {
                    self.rest = rest;
                    Open::Node(self.node(kind))
                } else {
                    Open::Fields(Vec::new())
                };
                self.open.push((open, None));
            }
            b'[' => {
                self.skip(1);
                self.open.push((Open::List(Vec::new()), None));
            }
            b'}' | b']' => {
                self.skip(1);
                let value = match self.open.pop()?.0 {
                    Open::Node(id) => {
                        let end = self.tree.nodes.len();
                        let node = self.tree.nodes.get_mut(id)?;
                        node.end = end;
                        complete(node);
                        Value::Node(id)
                    }
                    Open::Fields(fields) => Value::Fields(fields),
                    Open::List(items) => Value::List(items),
                };
                self.add(value);
            }
            b',' => self.skip(1),
            b'"' => {
                let written = self.string();
                if self.rest.starts_with(':') {
                    self.skip(1);
                    let name = match written.trim_matches('"') {
                        "start" => Some("start"),
                        "end" => Some("end"),
                        written => name(written),
                    };
                    self.open.last_mut()?.1 = name;
                } else {
                    let text = if written.contains('\\') {
                        serde_json::from_str(written).unwrap_or_default()
                    } else {
                        written.trim_matches('"').to_owned()
                    };
                    self.add(Value::Text(text));
                }
            }
            _ => {
                let end = self.rest.find([',', '}', ']']).unwrap_or(self.rest.len());
                let (word, rest) = self.rest.split_at_checked(end)?;
                self.rest = rest;
                self.add(match word {
                    "true" => Value::Boolean(true),
                    "false" => Value::Boolean(false),
                    word => word.parse().map_or(Value::Null, Value::Number),
                });
            }
        }
        Some(())
    }

    fn skip(&mut self, bytes: usize) {
        self.rest = self.rest.get(bytes..).unwrap_or_default();
    }

    /// Takes a string with its quotes.
    fn string(&mut self) -> &'j str {
        let mut is_escaped = false;
        let end = self.rest.bytes().skip(1).position(|byte| {
            let is_end = byte == b'"' && !is_escaped;
            is_escaped = byte == b'\\' && !is_escaped;
            is_end
        });
        let end = end.map_or(self.rest.len(), |end| end + 2);
        let (string, rest) = self.rest.split_at_checked(end).unwrap_or((self.rest, ""));
        self.rest = rest;
        string
    }

    fn node(&mut self, kind: &'static str) -> TreeId {
        let parent = self.open.iter().rev().find_map(|(open, _)| match open {
            Open::Node(id) => Some(*id),
            _ => None,
        });
        let id = self.tree.nodes.len();
        let span = Some(Span::new(0, 0));
        self.tree.nodes.push(TreeNode { kind, span, parent, end: id + 1, values: Vec::new() });
        id
    }

    fn add(&mut self, value: Value) {
        let Some((open, name)) = self.open.last_mut() else { return };
        let fields = match open {
            Open::List(items) => return items.push(value),
            Open::Fields(fields) => fields,
            Open::Node(id) => {
                let Some(node) = self.tree.nodes.get_mut(*id) else { return };
                if let (Some(name @ ("start" | "end")), Value::Number(at)) = (*name, &value) {
                    #[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                    let at = *at as u32;
                    let span = node.span.get_or_insert(Span::new(0, 0));
                    *(if name == "start" { &mut span.start } else { &mut span.end }) = at;
                    return;
                }
                &mut node.values
            }
        };
        if let Some(name) = *name {
            fields.push((name, value));
        }
    }
}

/// Reads of a tree by the names of `ESTree`.
impl Tree {
    pub(super) fn value(&self, id: TreeId, name: &str) -> Option<&Value> {
        field(&self.nodes.get(id)?.values, name)
    }

    pub(super) fn child(&self, id: TreeId, name: &str) -> Option<TreeId> {
        match self.value(id, name)? {
            Value::Node(child) => Some(*child),
            _ => None,
        }
    }

    /// The nodes of a list, without its holes.
    pub(super) fn children(&self, id: TreeId, name: &str) -> impl Iterator<Item = TreeId> + '_ {
        let items = match self.value(id, name) {
            Some(Value::List(items)) => items.as_slice(),
            _ => &[],
        };
        items.iter().filter_map(|item| match item {
            Value::Node(child) => Some(*child),
            _ => None,
        })
    }

    pub(super) fn text(&self, id: TreeId, name: &str) -> Option<&str> {
        match self.value(id, name)? {
            Value::Text(text) => Some(text),
            _ => None,
        }
    }

    pub(super) fn flag(&self, id: TreeId, name: &str) -> bool {
        matches!(self.value(id, name), Some(Value::Boolean(true)))
    }

    pub(super) fn kind(&self, id: TreeId) -> &'static str {
        self.nodes.get(id).map_or("", |node| node.kind)
    }

    pub(super) fn parent(&self, id: TreeId) -> Option<TreeId> {
        self.nodes.get(id)?.parent
    }

    pub(super) fn span(&self, id: TreeId) -> Span {
        self.nodes.get(id).and_then(|node| node.span).unwrap_or(Span::new(0, 0))
    }

    /// The name of an `Identifier`.
    pub(super) fn identifier(&self, id: TreeId) -> Option<&str> {
        self.text(id, "name").filter(|_| self.kind(id) == "Identifier")
    }
}

#[cfg(test)]
#[path = "estree_tests.rs"]
mod tests;
