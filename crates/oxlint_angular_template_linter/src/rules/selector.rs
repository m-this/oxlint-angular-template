//! Selectors on the nodes of a template: the part of [esquery](https://github.com/estools/esquery)
//! listed in the README. The rest is refused.

use regex::Regex;

use super::{
    directive_names::compile,
    syntax_tree::{KINDS, Tree, TreeId, TreeNode, Value},
};

/// Bounds the recursion on a selector.
const SELECTOR_BYTES_MAX: usize = 4096;
const NESTING_DEPTH_MAX: usize = 16;

#[derive(Debug)]
pub(super) enum Selector {
    /// `*`.
    Any,
    Kind(&'static str),
    Attribute(&'static str, Test),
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
    /// The node a `:has(> a)` is on.
    Scope,
}

#[derive(Debug)]
pub(super) enum Test {
    Exists,
    Equals(String),
    Differs(String),
    Matches(Regex),
    MatchesNot(Regex),
}

impl Selector {
    pub(super) fn parse(text: &str) -> Result<Self, String> {
        if text.len() > SELECTOR_BYTES_MAX {
            return Err(format!("is longer than {SELECTOR_BYTES_MAX} bytes"));
        }
        let mut parser = Parser { rest: text, depth: 0 };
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
            Self::Attribute(name, test) => test.accepts(value(node, name)),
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
            Self::Scope => Some(id) == scope,
        }
    }
}

fn value<'t>(node: &'t TreeNode, name: &str) -> Option<&'t Value> {
    node.values.iter().find(|(key, _)| *key == name).map(|(_, value)| value)
}

impl Test {
    fn accepts(&self, value: Option<&Value>) -> bool {
        // As esquery, which compares what JavaScript writes, and only looks for patterns in strings
        let written = || match value {
            None => "undefined".to_owned(),
            Some(Value::Null) => "null".to_owned(),
            Some(Value::Boolean(value)) => value.to_string(),
            Some(Value::Number(value)) => value.to_string(),
            Some(Value::Text(value)) => value.clone(),
        };
        let is_match =
            |regex: &Regex| matches!(value, Some(Value::Text(text)) if regex.is_match(text));
        match self {
            Self::Exists => !matches!(value, None | Some(Value::Null)),
            Self::Equals(text) => written() == *text,
            Self::Differs(text) => written() != *text,
            Self::Matches(regex) => is_match(regex),
            Self::MatchesNot(regex) => !is_match(regex),
        }
    }
}

struct Parser<'s> {
    rest: &'s str,
    depth: usize,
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
            let name = self.word();
            if !name.is_empty() {
                let kind = KINDS.iter().find(|(kind, _)| *kind == name);
                let (kind, names) =
                    kind.ok_or_else(|| format!("\"{name}\" is not a node of a template"))?;
                parts.push(Selector::Kind(kind));
                attributes = Some((*kind, *names));
            }
        }
        loop {
            if self.take("[") {
                parts.push(self.attribute(attributes)?);
            } else if self.take(":") {
                parts.push(self.pseudo_class()?);
            } else if parts.is_empty() {
                return Err(self.unexpected());
            } else {
                return Ok(Selector::All(parts));
            }
        }
    }

    fn pseudo_class(&mut self) -> Result<Selector, String> {
        let name = self.word();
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

    /// What follows a `[`. `of` is the kind of node it is on and what can be tested there.
    fn attribute(&mut self, of: Option<(&str, &[&'static str])>) -> Result<Selector, String> {
        self.skip_spaces();
        let written = self.take_while(|it| {
            !it.is_whitespace() && !matches!(it, ']' | '[' | '=' | '!' | '<' | '>' | '~')
        });
        let name = match of {
            Some((kind, names)) => names
                .iter()
                .find(|name| **name == written)
                .ok_or_else(|| format!("\"{written}\" cannot be tested on {kind}"))?,
            None => KINDS
                .iter()
                .flat_map(|(_, names)| *names)
                .find(|name| **name == written)
                .ok_or_else(|| format!("\"{written}\" cannot be tested on any node"))?,
        };
        self.skip_spaces();
        let test = if self.take("!=") {
            self.value(true)?
        } else if self.take("=") {
            self.value(false)?
        } else {
            Test::Exists
        };
        self.skip_spaces();
        self.expect("]")?;
        Ok(Selector::Attribute(name, test))
    }

    fn value(&mut self, is_negated: bool) -> Result<Test, String> {
        self.skip_spaces();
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

#[cfg(test)]
#[path = "selector_tests.rs"]
mod tests;
