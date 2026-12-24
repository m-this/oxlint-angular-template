//! Selectors on the nodes of a TypeScript file, those of [esquery](https://github.com/estools/esquery),
//! and on the nodes of a template, the part of them listed in the README. The rest is refused.

use regex::Regex;

use super::{
    directive_names::compile,
    estree::{self, field},
    syntax_tree::{KINDS, Tree, TreeId, TreeNode, Value},
};

/// Bounds the recursion on a selector.
const SELECTOR_BYTES_MAX: usize = 4096;
const NESTING_DEPTH_MAX: usize = 16;

/// What a selector is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Language {
    Template,
    TypeScript,
}

#[derive(Debug)]
pub(super) enum Selector {
    /// `*`.
    Any,
    Kind(&'static str),
    /// `[callee.name='a']`.
    Attribute(Vec<Step>, Test),
    /// `.arguments`: the node is there in its parent, or further up in `.a.b`.
    Field(Vec<&'static str>),
    /// `:function`.
    Class(Class),
    /// `:nth-child(1)`, and `:nth-last-child(1)` when it counts from the end.
    Nth {
        position: usize,
        from_end: bool,
    },
    /// `Element[name='a']`.
    All(Vec<Selector>),
    /// `:matches()`, `:is()` and what commas separate.
    Either(Vec<Selector>),
    Not(Box<Selector>),
    Has(Box<Selector>),
    /// `a > b`.
    Child(Box<Selector>, Box<Selector>),
    /// `a b`.
    Descendant(Box<Selector>, Box<Selector>),
    /// `a ~ b`.
    Sibling(Box<Selector>, Box<Selector>),
    /// `a + b`.
    Adjacent(Box<Selector>, Box<Selector>),
    /// The node a `:has(> a)` is on.
    Scope,
}

/// A step of the path to what an attribute tests.
#[derive(Debug)]
pub(super) enum Step {
    Name(&'static str),
    Index(usize),
    Type,
    Parent,
    Length,
}

#[derive(Clone, Copy, Debug)]
pub(super) enum Class {
    Statement,
    Declaration,
    Pattern,
    Expression,
    Function,
}

#[derive(Debug)]
pub(super) enum Test {
    Exists,
    Equals(String),
    Differs(String),
    Matches(Regex),
    MatchesNot(Regex),
    /// `[a=type(string)]`, or `!=`.
    Type {
        name: String,
        is_negated: bool,
    },
    Compares(Order, Literal),
}

#[derive(Clone, Copy, Debug)]
pub(super) enum Order {
    Less,
    AtMost,
    More,
    AtLeast,
}

#[derive(Debug)]
pub(super) enum Literal {
    Number(f64),
    Text(String),
}

impl Selector {
    pub(super) fn parse(text: &str, language: Language) -> Result<Self, String> {
        if text.len() > SELECTOR_BYTES_MAX {
            return Err(format!("is longer than {SELECTOR_BYTES_MAX} bytes"));
        }
        let mut parser = Parser { rest: text, depth: 0, language };
        let selector = parser.list(false)?;
        if parser.rest.is_empty() { Ok(selector) } else { Err(parser.unexpected()) }
    }

    pub(super) fn matches(&self, tree: &Tree, id: TreeId) -> bool {
        self.matches_in(tree, id, None)
    }

    /// Whether the node `id` matches, with `scope` as the root of the tree.
    fn matches_in(&self, tree: &Tree, id: TreeId, scope: Option<TreeId>) -> bool {
        let Some(node) = tree.nodes.get(id) else { return false };
        let parent = |id: &TreeId| {
            tree.nodes.get(*id).and_then(|node| node.parent).filter(|_| Some(*id) != scope)
        };
        match self {
            Self::Any => true,
            Self::Kind(kind) => node.kind == *kind,
            Self::Attribute(path, test) => test.accepts(&Found::at(tree, id, path)),
            Self::Field(path) => {
                let around = std::iter::successors(parent(&id), parent).nth(path.len() - 1);
                around.is_some_and(|around| is_in_path(tree, id, &Value::Node(around), path))
            }
            Self::Class(class) => class.has(tree, node),
            Self::Nth { position, from_end } => {
                lists_with(tree, id, scope).any(|(items, index)| {
                    let place = if *from_end { items.len() - index } else { index + 1 };
                    place == *position
                })
            }
            Self::All(all) => all.iter().all(|it| it.matches_in(tree, id, scope)),
            Self::Either(either) => either.iter().any(|it| it.matches_in(tree, id, scope)),
            Self::Not(selector) => !selector.matches_in(tree, id, scope),
            Self::Has(selector) => {
                (id..node.end).any(|inside| selector.matches_in(tree, inside, Some(id)))
            }
            Self::Child(outer, inner) => {
                inner.matches_in(tree, id, scope)
                    && parent(&id).is_some_and(|parent| outer.matches_in(tree, parent, scope))
            }
            Self::Descendant(outer, inner) => {
                inner.matches_in(tree, id, scope)
                    && std::iter::successors(parent(&id), parent)
                        .any(|around| outer.matches_in(tree, around, scope))
            }
            Self::Sibling(before, inner) => {
                let is_before = |item: &Value| matches!(item, Value::Node(item) if before.matches_in(tree, *item, scope));
                inner.matches_in(tree, id, scope)
                    && lists_with(tree, id, scope)
                        .any(|(items, index)| items.iter().take(index).any(is_before))
            }
            Self::Adjacent(before, inner) => {
                let is_before = |item: &Value| matches!(item, Value::Node(item) if before.matches_in(tree, *item, scope));
                inner.matches_in(tree, id, scope)
                    && lists_with(tree, id, scope).any(|(items, index)| {
                        index.checked_sub(1).and_then(|last| items.get(last)).is_some_and(is_before)
                    })
            }
            Self::Scope => Some(id) == scope,
        }
    }
}

impl Tree {
    pub(super) fn select<'t>(
        &'t self,
        selector: &'t Selector,
    ) -> impl Iterator<Item = TreeId> + 't {
        (0..self.nodes.len()).filter(|id| selector.matches(self, *id))
    }
}

/// The lists of the parent of a node that have it, and where.
fn lists_with(
    tree: &Tree,
    id: TreeId,
    scope: Option<TreeId>,
) -> impl Iterator<Item = (&[Value], usize)> {
    let parent = tree.nodes.get(id).and_then(|node| node.parent).filter(|_| Some(id) != scope);
    let values = parent.and_then(|parent| tree.nodes.get(parent)).map(|parent| &parent.values);
    values.into_iter().flatten().filter_map(move |(_, value)| {
        let Value::List(items) = value else { return None };
        let index = items.iter().position(|item| *item == Value::Node(id))?;
        Some((items.as_slice(), index))
    })
}

/// Whether `path` goes from `value` to the node `id`, through any item of the lists on the way.
fn is_in_path(tree: &Tree, id: TreeId, value: &Value, path: &[&'static str]) -> bool {
    let Some((name, path)) = path.split_first() else { return *value == Value::Node(id) };
    let next = match value {
        Value::Node(node) => tree.value(*node, name),
        Value::Fields(fields) => field(fields, name),
        _ => None,
    };
    match next {
        Some(Value::List(items)) => items.iter().any(|item| is_in_path(tree, id, item, path)),
        Some(next) => is_in_path(tree, id, next, path),
        None => false,
    }
}

impl Class {
    fn has(self, tree: &Tree, node: &TreeNode) -> bool {
        let kind = node.kind;
        let is_expression = || {
            let is_in_meta_property =
                || node.parent.is_some_and(|parent| tree.kind(parent) == "MetaProperty");
            kind.ends_with("Expression")
                || kind.ends_with("Literal")
                || kind == "MetaProperty"
                || (kind == "Identifier" && !is_in_meta_property())
        };
        match self {
            Self::Statement => kind.ends_with("Statement") || kind.ends_with("Declaration"),
            Self::Declaration => kind.ends_with("Declaration"),
            Self::Pattern => kind.ends_with("Pattern") || is_expression(),
            Self::Expression => is_expression(),
            Self::Function => matches!(
                kind,
                "FunctionDeclaration" | "FunctionExpression" | "ArrowFunctionExpression"
            ),
        }
    }
}

/// What a path leads to.
enum Found<'t> {
    Nothing,
    Kind(&'static str),
    Length(usize),
    Value(&'t Value),
    Node(TreeId),
}

impl<'t> Found<'t> {
    fn at(tree: &'t Tree, id: TreeId, path: &[Step]) -> Self {
        let mut found = Self::Node(id);
        for step in path {
            found = found.next(tree, step);
        }
        found
    }

    fn next(self, tree: &'t Tree, step: &Step) -> Self {
        let of_value = |value: Option<&'t Value>| match value {
            Some(Value::Node(id)) => Self::Node(*id),
            Some(value) => Self::Value(value),
            None => Self::Nothing,
        };
        match (self, step) {
            (Self::Node(id), Step::Name(name)) => of_value(tree.value(id, name)),
            (Self::Node(id), Step::Type) => Self::Kind(tree.kind(id)),
            (Self::Node(id), Step::Parent) => tree.parent(id).map_or(Self::Nothing, Self::Node),
            (Self::Value(Value::Fields(fields)), Step::Name(name)) => of_value(field(fields, name)),
            (Self::Value(Value::List(items)), Step::Index(index)) => of_value(items.get(*index)),
            (Self::Value(Value::List(items)), Step::Length) => Self::Length(items.len()),
            (Self::Value(Value::Text(text)), Step::Length) => {
                Self::Length(text.encode_utf16().count())
            }
            _ => Self::Nothing,
        }
    }

    /// As JavaScript writes it.
    fn written(&self) -> String {
        match self {
            Self::Nothing => "undefined".to_owned(),
            Self::Kind(kind) => (*kind).to_owned(),
            Self::Length(length) => length.to_string(),
            Self::Value(Value::Null) => "null".to_owned(),
            Self::Value(Value::Boolean(value)) => value.to_string(),
            Self::Value(Value::Number(value)) => value.to_string(),
            Self::Value(Value::Text(value) | Value::Written(value)) => value.clone(),
            Self::Value(_) | Self::Node(_) => "[object Object]".to_owned(),
        }
    }

    fn text(&self) -> Option<&str> {
        match self {
            Self::Kind(kind) => Some(kind),
            Self::Value(Value::Text(text)) => Some(text),
            _ => None,
        }
    }

    /// As JavaScript compares it.
    #[expect(clippy::cast_precision_loss, reason = "sources are too short for that")]
    fn number(&self) -> f64 {
        match self {
            Self::Length(length) => *length as f64,
            Self::Value(Value::Number(number)) => *number,
            Self::Value(Value::Boolean(value)) => f64::from(u8::from(*value)),
            Self::Value(Value::Null) => 0.0,
            Self::Value(Value::Text(text)) if text.trim().is_empty() => 0.0,
            Self::Value(Value::Text(text)) => text.trim().parse().unwrap_or(f64::NAN),
            _ => f64::NAN,
        }
    }

    /// Its `typeof`.
    fn type_name(&self) -> &'static str {
        match self {
            Self::Nothing => "undefined",
            Self::Kind(_) | Self::Value(Value::Text(_)) => "string",
            Self::Length(_) | Self::Value(Value::Number(_)) => "number",
            Self::Value(Value::Boolean(_)) => "boolean",
            Self::Value(_) | Self::Node(_) => "object",
        }
    }
}

impl Test {
    /// As esquery, which compares what JavaScript writes, and only looks for patterns in strings.
    fn accepts(&self, found: &Found<'_>) -> bool {
        let is_match = |regex: &Regex| found.text().is_some_and(|text| regex.is_match(text));
        match self {
            Self::Exists => !matches!(found, Found::Nothing | Found::Value(Value::Null)),
            Self::Equals(text) => {
                found.text().map_or_else(|| found.written() == *text, |it| it == text)
            }
            Self::Differs(text) => {
                found.text().map_or_else(|| found.written() != *text, |it| it != text)
            }
            Self::Matches(regex) => is_match(regex),
            Self::MatchesNot(regex) => !regex.is_match(&found.written()),
            Self::Type { name, is_negated } => (found.type_name() == name) != *is_negated,
            Self::Compares(order, literal) => {
                let ordering = match (literal, found.text()) {
                    (Literal::Text(text), Some(found)) => Some(found.cmp(text.as_str())),
                    (Literal::Text(text), None)
                        if found.type_name() == "object"
                            && !matches!(found, Found::Value(Value::Null)) =>
                    {
                        Some(found.written().cmp(text))
                    }
                    (Literal::Text(text), None) => {
                        let number = text.trim().parse().unwrap_or(f64::NAN);
                        found.number().partial_cmp(&number)
                    }
                    (Literal::Number(number), _) => found.number().partial_cmp(number),
                };
                ordering.is_some_and(|ordering| match order {
                    Order::Less => ordering.is_lt(),
                    Order::AtMost => ordering.is_le(),
                    Order::More => ordering.is_gt(),
                    Order::AtLeast => ordering.is_ge(),
                })
            }
        }
    }
}

struct Parser<'s> {
    rest: &'s str,
    depth: usize,
    language: Language,
}

impl<'s> Parser<'s> {
    fn unexpected(&self) -> String {
        match self.rest.chars().next() {
            Some(character) => format!("\"{character}\" is not supported, at \"{}\"", self.rest),
            None => "ends too early".to_owned(),
        }
    }

    fn skip_spaces(&mut self) {
        self.rest = self.rest.trim_start();
    }

    fn take(&mut self, token: &str) -> bool {
        let rest = self.rest.strip_prefix(token);
        self.rest = rest.unwrap_or(self.rest);
        rest.is_some()
    }

    fn expect(&mut self, token: &str) -> Result<(), String> {
        if self.take(token) { Ok(()) } else { Err(self.unexpected()) }
    }

    fn take_while(&mut self, is_in: impl Fn(char) -> bool) -> &'s str {
        let end = self.rest.find(|it| !is_in(it)).unwrap_or(self.rest.len());
        let (taken, rest) = self.rest.split_at_checked(end).unwrap_or((self.rest, ""));
        self.rest = rest;
        taken
    }

    fn word(&mut self) -> &'s str {
        self.take_while(|it| it.is_ascii_alphanumeric() || matches!(it, '_' | '$' | '-'))
    }

    fn is_for(&self, language: Language) -> bool {
        self.language == language
    }

    /// Selectors separated by commas. In `:has()` each may start with `>`.
    fn list(&mut self, is_relative: bool) -> Result<Selector, String> {
        let mut selectors = vec![self.complex(is_relative)?];
        while self.take(",") {
            selectors.push(self.complex(is_relative)?);
        }
        Ok(Selector::Either(selectors))
    }

    fn complex(&mut self, is_relative: bool) -> Result<Selector, String> {
        self.skip_spaces();
        let mut selector = if is_relative && self.take(">") {
            self.skip_spaces();
            Selector::Child(Box::new(Selector::Scope), Box::new(self.compound()?))
        } else {
            self.compound()?
        };
        loop {
            let before = self.rest.len();
            self.skip_spaces();
            if self.rest.is_empty() || self.rest.starts_with([',', ')']) {
                return Ok(selector);
            }
            if self.take(">") {
                self.skip_spaces();
                selector = Selector::Child(Box::new(selector), Box::new(self.compound()?));
            } else if self.is_for(Language::TypeScript) && self.take("~") {
                self.skip_spaces();
                selector = Selector::Sibling(Box::new(selector), Box::new(self.compound()?));
            } else if self.is_for(Language::TypeScript) && self.take("+") {
                self.skip_spaces();
                selector = Selector::Adjacent(Box::new(selector), Box::new(self.compound()?));
            } else if self.rest.len() < before {
                selector = Selector::Descendant(Box::new(selector), Box::new(self.compound()?));
            } else {
                return Err(self.unexpected());
            }
        }
    }

    fn compound(&mut self) -> Result<Selector, String> {
        let mut parts = Vec::new();
        let mut attributes = None;
        if self.take("*") {
            parts.push(Selector::Any);
        } else {
            let is_marked = self.is_for(Language::TypeScript) && self.take("#");
            let name = self.word();
            if is_marked && name.is_empty() {
                return Err(self.unexpected());
            }
            if !name.is_empty() {
                let kind = match self.language {
                    Language::Template => KINDS.iter().find(|(kind, _)| *kind == name).copied(),
                    Language::TypeScript => estree::kind(name).map(|kind| (kind, [].as_slice())),
                };
                let (kind, names) = kind.ok_or_else(|| match self.language {
                    Language::Template => format!("\"{name}\" is not a node of a template"),
                    Language::TypeScript => format!("\"{name}\" is not a node of TypeScript"),
                })?;
                parts.push(Selector::Kind(kind));
                attributes = Some((kind, names));
            }
        }
        loop {
            if self.take("[") {
                parts.push(self.attribute(attributes)?);
            } else if self.take(":") {
                parts.push(self.pseudo_class()?);
            } else if self.is_for(Language::TypeScript) && self.take(".") {
                parts.push(self.field()?);
            } else if parts.is_empty() {
                return Err(self.unexpected());
            } else {
                return Ok(Selector::All(parts));
            }
        }
    }

    fn pseudo_class(&mut self) -> Result<Selector, String> {
        let name = self.word();
        if self.is_for(Language::TypeScript)
            && let Some(selector) = self.typescript_class(name)?
        {
            return Ok(selector);
        }
        if !matches!(name, "matches" | "is" | "not" | "has") || !self.take("(") {
            return Err(format!("\":{name}\" is not supported"));
        }
        self.depth += 1;
        if self.depth > NESTING_DEPTH_MAX {
            return Err(format!("is nested more than {NESTING_DEPTH_MAX} levels deep"));
        }
        let list = self.list(name == "has")?;
        self.expect(")")?;
        self.depth -= 1;
        Ok(match name {
            "not" => Selector::Not(Box::new(list)),
            "has" => Selector::Has(Box::new(list)),
            _ => list,
        })
    }

    /// The classes that only TypeScript has.
    fn typescript_class(&mut self, name: &str) -> Result<Option<Selector>, String> {
        let nth = |position, from_end| Some(Selector::Nth { position, from_end });
        Ok(match name.to_ascii_lowercase().as_str() {
            "statement" => Some(Selector::Class(Class::Statement)),
            "declaration" => Some(Selector::Class(Class::Declaration)),
            "pattern" => Some(Selector::Class(Class::Pattern)),
            "expression" => Some(Selector::Class(Class::Expression)),
            "function" => Some(Selector::Class(Class::Function)),
            "first-child" => nth(1, false),
            "last-child" => nth(1, true),
            "nth-child" | "nth-last-child" => {
                self.expect("(")?;
                self.skip_spaces();
                let position = self.take_while(|it| it.is_ascii_digit()).parse();
                let position = position.map_err(|_| self.unexpected())?;
                self.skip_spaces();
                self.expect(")")?;
                nth(position, name == "nth-last-child")
            }
            _ => None,
        })
    }

    /// What follows the `.` of `.callee.object`.
    fn field(&mut self) -> Result<Selector, String> {
        let mut path = Vec::new();
        loop {
            let written = self.word();
            let name = estree::name(written);
            path.push(name.ok_or_else(|| format!("no node of TypeScript has \"{written}\""))?);
            if !self.take(".") {
                return Ok(Selector::Field(path));
            }
        }
    }

    /// What follows a `[`. `of` is the kind of node it is on and what can be tested there.
    fn attribute(&mut self, of: Option<(&str, &[&'static str])>) -> Result<Selector, String> {
        self.skip_spaces();
        let written = self.take_while(|it| {
            !it.is_whitespace() && !matches!(it, ']' | '[' | '=' | '!' | '<' | '>' | '~')
        });
        let path = if self.is_for(Language::TypeScript) {
            path(written)?
        } else {
            vec![Step::Name(template_name(written, of)?)]
        };
        self.skip_spaces();
        let is_negated = self.take("!=");
        let test = if is_negated || self.take("=") {
            self.value(is_negated)?
        } else if self.is_for(Language::TypeScript) && self.rest.starts_with(['<', '>']) {
            self.comparison()?
        } else {
            Test::Exists
        };
        self.skip_spaces();
        self.expect("]")?;
        Ok(Selector::Attribute(path, test))
    }

    /// What follows the name in `[params.length>2]`.
    fn comparison(&mut self) -> Result<Test, String> {
        let is_less = self.take("<");
        if !is_less {
            self.expect(">")?;
        }
        let order = match (is_less, self.take("=")) {
            (true, false) => Order::Less,
            (true, true) => Order::AtMost,
            (false, false) => Order::More,
            (false, true) => Order::AtLeast,
        };
        let is_quoted = self.rest.trim_start().starts_with(['\'', '"']);
        let Test::Equals(text) = self.value(false)? else { return Err(self.unexpected()) };
        let number = text.parse().ok().filter(|_| !is_quoted);
        Ok(Test::Compares(order, number.map_or(Literal::Text(text), Literal::Number)))
    }

    fn value(&mut self, is_negated: bool) -> Result<Test, String> {
        self.skip_spaces();
        if self.is_for(Language::TypeScript) && self.take("type(") {
            self.skip_spaces();
            let name = self.take_while(|it| it.is_ascii_lowercase());
            let types = ["string", "number", "boolean", "object", "undefined"];
            if !types.contains(&name) {
                return Err(format!("nothing has the type \"{name}\""));
            }
            self.skip_spaces();
            self.expect(")")?;
            return Ok(Test::Type { name: name.to_owned(), is_negated });
        }
        if self.take("/") {
            let pattern = self.pattern()?;
            let flags = self.word();
            let regex = compile(pattern, flags).map_err(|error| format!("/{pattern}/: {error}"))?;
            return Ok(if is_negated { Test::MatchesNot(regex) } else { Test::Matches(regex) });
        }
        let text = if self.take("'") {
            self.string('\'')?
        } else if self.take("\"") {
            self.string('"')?
        } else {
            let word = self
                .take_while(|it| it.is_ascii_alphanumeric() || matches!(it, '_' | '$' | '-' | '.'));
            if word.is_empty() || self.rest.starts_with('(') {
                return Err(self.unexpected());
            }
            let is_number = word.bytes().all(|byte| byte.is_ascii_digit() || byte == b'.');
            match word.parse::<f64>() {
                Ok(number) if is_number => number.to_string(),
                _ => word.to_owned(),
            }
        };
        Ok(if is_negated { Test::Differs(text) } else { Test::Equals(text) })
    }

    /// Up to the `/` that ends a regular expression.
    fn pattern(&mut self) -> Result<&'s str, String> {
        let mut is_escaped = false;
        let mut is_in_class = false;
        let end = self.rest.find(|character| {
            if is_escaped {
                is_escaped = false;
                return false;
            }
            match character {
                '\\' => is_escaped = true,
                '[' => is_in_class = true,
                ']' => is_in_class = false,
                _ => {}
            }
            character == '/' && !is_in_class
        });
        let (pattern, rest) = end
            .and_then(|end| Some((self.rest.get(..end)?, self.rest.get(end + 1..)?)))
            .filter(|(pattern, _)| !pattern.is_empty())
            .ok_or_else(|| "has a regular expression without its end".to_owned())?;
        self.rest = rest;
        Ok(pattern)
    }

    fn string(&mut self, quote: char) -> Result<String, String> {
        let mut text = String::new();
        let mut characters = self.rest.chars();
        while let Some(character) = characters.next() {
            match character {
                '\\' => text.push(match characters.next() {
                    Some('b') => '\u{8}',
                    Some('f') => '\u{c}',
                    Some('n') => '\n',
                    Some('r') => '\r',
                    Some('t') => '\t',
                    Some('v') => '\u{b}',
                    Some(character) => character,
                    None => break,
                }),
                character if character == quote => {
                    self.rest = characters.as_str();
                    return Ok(text);
                }
                character => text.push(character),
            }
        }
        Err("has a string without its end".to_owned())
    }
}

/// The name of what can be tested on a node of a template, of the kind and with the names of `of`.
fn template_name(
    written: &str,
    of: Option<(&str, &[&'static str])>,
) -> Result<&'static str, String> {
    let mut names = match of {
        Some((_, names)) => names.iter().collect::<Vec<_>>(),
        None => KINDS.iter().flat_map(|(_, names)| *names).collect(),
    }
    .into_iter();
    names.find(|name| **name == written).copied().ok_or_else(|| match of {
        Some((kind, _)) => format!("\"{written}\" cannot be tested on {kind}"),
        None => format!("\"{written}\" cannot be tested on any node"),
    })
}

/// The path of an attribute of TypeScript, such as `callee.object.name`.
fn path(written: &str) -> Result<Vec<Step>, String> {
    let steps = written.split('.').map(|step| match step {
        "type" => Some(Step::Type),
        "parent" => Some(Step::Parent),
        "length" => Some(Step::Length),
        step => match step.parse() {
            Ok(index) => Some(Step::Index(index)),
            Err(_) => estree::name(step).map(Step::Name),
        },
    });
    let steps = steps.collect::<Option<Vec<_>>>();
    steps.ok_or_else(|| format!("no node of TypeScript has \"{written}\""))
}

#[cfg(test)]
#[path = "selector_tests.rs"]
mod tests;
