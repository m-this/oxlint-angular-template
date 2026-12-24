//! The tree angular-eslint gives ESLint for a template, whose names selectors use.

use oxlint_angular_template_syntax::{
    Span, Template,
    ast::{
        self, AngularAttribute, AngularBlock, AngularBlockKind, AngularBlockParameterKind,
        AngularTemplateBinding, Attribute, AttributeKind, Element, NodeId, NodeKind,
    },
};

use super::bindings::{Binding, Role, bindings, element_name};
use crate::Context;

mod expressions;

/// The kinds of node, with what a selector can test on each.
pub(super) const KINDS: [(&str, &[&str]); 56] = [
    ("Program", &[]),
    ("Element", &["name"]),
    ("Template", &["tagName"]),
    ("Content", &["name", "selector"]),
    ("TextAttribute", &["name", "value"]),
    ("BoundAttribute", &["name"]),
    ("BoundEvent", &["name", "target"]),
    ("Text", &["value"]),
    ("BoundText", &[]),
    ("Icu", &[]),
    ("LetDeclaration", &["name"]),
    ("IfBlock", &[]),
    ("IfBlockBranch", &[]),
    ("ForLoopBlock", &[]),
    ("ForLoopBlockEmpty", &[]),
    ("SwitchBlock", &[]),
    ("SwitchBlockCaseGroup", &[]),
    ("SwitchBlockCase", &[]),
    ("DeferredBlock", &[]),
    ("DeferredBlockPlaceholder", &[]),
    ("DeferredBlockLoading", &[]),
    ("DeferredBlockError", &[]),
    ("BoundDeferredTrigger", &[]),
    ("BoundaryBlock", &[]),
    ("BoundaryErrorBlock", &[]),
    ("Object", &["key"]),
    ("ASTWithSource", &[]),
    ("Interpolation", &[]),
    ("Chain", &[]),
    ("EmptyExpr", &[]),
    ("ImplicitReceiver", &[]),
    ("ThisReceiver", &[]),
    ("PropertyRead", &["name"]),
    ("SafePropertyRead", &["name"]),
    ("KeyedRead", &[]),
    ("SafeKeyedRead", &[]),
    ("Call", &[]),
    ("SafeCall", &[]),
    ("BindingPipe", &["name"]),
    ("LiteralPrimitive", &["value"]),
    ("LiteralArray", &[]),
    ("LiteralMap", &[]),
    ("SpreadElement", &[]),
    ("TemplateLiteral", &[]),
    ("TemplateLiteralElement", &[]),
    ("TaggedTemplateLiteral", &[]),
    ("RegularExpressionLiteral", &[]),
    ("Binary", &["operation"]),
    ("Unary", &["operator"]),
    ("PrefixNot", &[]),
    ("NonNullAssert", &[]),
    ("Conditional", &[]),
    ("ParenthesizedExpression", &[]),
    ("ArrowFunction", &[]),
    ("TypeofExpression", &[]),
    ("VoidExpression", &[]),
];

#[derive(Clone, Debug, PartialEq)]
pub(super) enum Value {
    Text(String),
    Number(f64),
    Boolean(bool),
    Null,
    /// The others are only in the tree of a TypeScript file.
    Node(TreeId),
    List(Vec<Value>),
    /// An object that is not a node, such as the `regex` of a `Literal`.
    Fields(Vec<(&'static str, Value)>),
    /// An object JavaScript writes so, such as a regular expression.
    Written(String),
}

pub(super) type TreeId = usize;

#[derive(Debug)]
pub(super) struct TreeNode {
    pub(super) kind: &'static str,
    /// Where to report it. angular-eslint gives some nodes no place.
    pub(super) span: Option<Span>,
    pub(super) parent: Option<TreeId>,
    /// The first node after it that is not inside it.
    pub(super) end: TreeId,
    pub(super) values: Vec<(&'static str, Value)>,
}

/// The nodes of a template or of a TypeScript file, each before what is inside it.
#[derive(Debug, Default)]
pub(crate) struct Tree {
    pub(super) nodes: Vec<TreeNode>,
}

impl Tree {
    pub(super) fn new(context: &Context<'_, '_>) -> Self {
        let mut builder = Builder::new(context);
        for (index, node) in context.template.root.nodes.iter().enumerate() {
            builder.node(index, node);
        }
        let mut tree = builder.tree;
        for id in (1..tree.nodes.len()).rev() {
            let Some(TreeNode { parent: Some(parent), end, .. }) = tree.nodes.get(id) else {
                continue;
            };
            let (parent, end) = (*parent, *end);
            if let Some(parent) = tree.nodes.get_mut(parent) {
                parent.end = parent.end.max(end);
            }
        }
        tree
    }

    fn push(
        &mut self,
        parent: Option<TreeId>,
        kind: &'static str,
        span: impl Into<Option<Span>>,
        values: Vec<(&'static str, Value)>,
    ) -> TreeId {
        let id = self.nodes.len();
        self.nodes.push(TreeNode { kind, span: span.into(), parent, end: id + 1, values });
        id
    }
}

/// Where the children of a node of the markup go.
#[derive(Clone, Copy, Debug)]
struct Place {
    parent: TreeId,
    /// Under `ngNonBindable`, where bindings are plain attributes and blocks are text.
    is_plain: bool,
    is_switch: bool,
}

struct Builder<'c, 't, 'a> {
    context: &'c Context<'t, 'a>,
    template: &'t Template<'a>,
    tree: Tree,
    /// By node of the markup, `None` when Angular drops what is in it.
    places: Vec<Option<Place>>,
    /// By node of the markup, the block its next child may belong to: an `@else` to its `@if`.
    open_blocks: Vec<Option<TreeId>>,
    /// The end of the last run of text, which is one node.
    text_end: u32,
}

impl<'c, 't, 'a> Builder<'c, 't, 'a> {
    fn new(context: &'c Context<'t, 'a>) -> Self {
        let template = context.template;
        let nodes_count = template.root.nodes.len();
        let mut tree = Tree::default();
        tree.push(None, "Program", Span::new(0, 0), Vec::new());
        Self {
            context,
            template,
            tree,
            places: Vec::with_capacity(nodes_count),
            open_blocks: vec![None; nodes_count],
            text_end: 0,
        }
    }

    fn node(&mut self, index: usize, node: &ast::Node<'a>) {
        let place = match node.parent {
            None => Some(Place { parent: 0, is_plain: false, is_switch: false }),
            Some(parent) => self.places.get(parent.index()).copied().flatten(),
        };
        let around = node.parent.map_or(0, NodeId::index);
        let is_after_block = self.open_blocks.get(around).is_some_and(Option::is_some);
        let is_blank = match &node.kind {
            NodeKind::Text(_) => self.context.text(node.span).trim().is_empty(),
            kind => matches!(kind, NodeKind::Comment(_) | NodeKind::AngularBlock(_)),
        };
        if !is_blank && let Some(open) = self.open_blocks.get_mut(around) {
            *open = None;
        }
        let inside = place.and_then(|place| match &node.kind {
            NodeKind::Document => Some(place),
            NodeKind::Element(element) => self.element(element, place),
            NodeKind::AngularBlock(block) if !place.is_plain => self.block(block, around, place),
            NodeKind::Text(_) | NodeKind::Interpolation(_) => {
                if !place.is_switch && node.span.start >= self.text_end {
                    self.text(index, is_after_block, place);
                }
                None
            }
            NodeKind::AngularLetDeclaration(declaration) if !place.is_plain => {
                let name = self.context.text(declaration.name).to_owned();
                let name = vec![("name", Value::Text(name))];
                let id = self.tree.push(Some(place.parent), "LetDeclaration", node.span, name);
                self.bound(declaration.value, id);
                None
            }
            NodeKind::AngularIcu(_) if !place.is_plain => {
                self.tree.push(Some(place.parent), "Icu", node.span, Vec::new());
                None
            }
            _ => None,
        });
        self.places.push(inside);
    }

    /// The run of text and `{{ }}` that starts at a node.
    fn text(&mut self, index: usize, is_after_block: bool, place: Place) {
        let nodes = &self.template.root.nodes;
        let first = NodeId::from_index(index);
        let next = |id: &NodeId| nodes.get(id.index()).and_then(|node| node.next);
        let siblings = std::iter::successors(Some(first), next);
        let run = siblings
            .filter_map(|id| nodes.get(id.index()))
            .take_while(|it| matches!(it.kind, NodeKind::Text(_) | NodeKind::Interpolation(_)))
            .collect::<Vec<_>>();
        let (Some(start), Some(last)) = (run.first(), run.last()) else { return };
        let span = Span::new(start.span.start, last.span.end);
        self.text_end = span.end;
        let written = self.context.text(span);
        // Angular looks for an `@else` past the space after an `@if`, and drops it even without one
        if is_after_block && written.trim().is_empty() {
            return;
        }
        // Angular leaves the space before a text out of its place
        let blank = u32::try_from(written.len() - written.trim_start().len()).unwrap_or(0);
        let shown = Span::new(span.start + blank, span.end);
        let interpolations = run
            .iter()
            .filter(|it| matches!(it.kind, NodeKind::Interpolation(_)))
            .map(|it| ast::Interpolation::expression(it.span))
            .collect::<Vec<_>>();
        if interpolations.is_empty() || place.is_plain {
            let value = Value::Text(self.template.decoded(span));
            self.tree.push(Some(place.parent), "Text", shown, vec![("value", value)]);
        } else {
            let id = self.tree.push(Some(place.parent), "BoundText", shown, Vec::new());
            self.interpolations(shown, &interpolations, id);
        }
    }

    /// Returns the place of its children.
    fn element(&mut self, element: &Element<'a>, place: Place) -> Option<Place> {
        if is_dropped(element, self.context) {
            return None;
        }
        let name = element_name(element, self.context);
        let span = element.start_tag;
        let named = |key, name: &str| vec![(key, Value::Text(name.to_owned()))];
        if place.is_plain {
            let id = self.tree.push(Some(place.parent), "Element", span, named("name", &name));
            for attribute in &element.attributes {
                if !matches!(attribute.kind, AttributeKind::StartTagComment(_)) {
                    self.text_attribute(self.context.text(attribute.name), attribute, id);
                }
            }
            return Some(Place { parent: id, ..place });
        }
        let is_template = element.key == "ng-template";
        let mut parent = place.parent;
        for attribute in &element.attributes {
            if let AttributeKind::Angular(kind @ AngularAttribute::Template(bindings)) =
                &attribute.kind
            {
                let tag = if is_template { Value::Null } else { Value::Text(name.clone()) };
                parent = self.tree.push(Some(parent), "Template", span, vec![("tagName", tag)]);
                let directive = kind.target(attribute.name);
                let bindings = bindings.iter().flat_map(|bindings| bindings.iter());
                self.directive(directive, bindings, parent);
            }
        }
        let id = if is_template {
            self.tree.push(Some(parent), "Template", span, named("tagName", &name))
        } else if element.key == "ng-content" {
            let selector = element
                .attributes
                .iter()
                .find(|it| self.context.text(it.name).eq_ignore_ascii_case("select"))
                .and_then(|it| Some(self.template.decoded(it.value?.span)))
                .filter(|selector| !selector.is_empty());
            let selector = Value::Text(selector.unwrap_or_else(|| "*".to_owned()));
            let mut values = named("name", &name);
            values.push(("selector", selector));
            self.tree.push(Some(parent), "Content", span, values)
        } else {
            self.tree.push(Some(parent), "Element", span, named("name", &name))
        };
        if element.key != "ng-content" {
            for binding in bindings(element, self.context) {
                if !is_template || !matches!(binding.role, Role::Text) {
                    self.binding(&binding, id);
                }
            }
        }
        let mut attributes = element.attributes.iter();
        let is_plain = attributes.any(|it| self.context.text(it.name) == "ngNonBindable");
        Some(Place { parent: id, is_plain, is_switch: false })
    }

    fn text_attribute(&mut self, name: &str, attribute: &Attribute<'a>, parent: TreeId) {
        let value = attribute.value.map(|value| self.template.decoded(value.span));
        let values = vec![
            ("name", Value::Text(name.to_owned())),
            ("value", Value::Text(value.unwrap_or_default())),
        ];
        self.tree.push(Some(parent), "TextAttribute", attribute.span(), values);
    }

    /// What `*ngFor="let a of b; trackBy: c"` binds: `ngFor`, `ngForOf` and `ngForTrackBy`.
    fn directive<'b>(
        &mut self,
        at: Span,
        bindings: impl Iterator<Item = &'b AngularTemplateBinding<'a>>,
        parent: TreeId,
    ) where
        'a: 'b,
    {
        let directive = self.context.text(at);
        let named = |name: String| ("name", Value::Text(name));
        let plain = |tree: &mut Tree, name, span| {
            let values = vec![named(name), ("value", Value::Text(String::new()))];
            tree.push(Some(parent), "TextAttribute", span, values);
        };
        let mut is_first = true;
        for binding in bindings {
            let own = matches!(binding, AngularTemplateBinding::Expression { key: None, .. });
            if is_first && !own {
                plain(&mut self.tree, directive.to_owned(), at);
            }
            is_first = false;
            let AngularTemplateBinding::Expression { key, expression, .. } = binding else {
                continue;
            };
            let key_text = key.map_or_default(|key| self.context.text(key));
            let mut letters = key_text.chars();
            let initial = letters.next().into_iter().flat_map(char::to_uppercase);
            let name = directive.chars().chain(initial).chain(letters).collect::<String>();
            let start = key.unwrap_or(at).start;
            if let Some(expression) = expression {
                let span = Span::new(start, expression.end);
                let id = self.tree.push(Some(parent), "BoundAttribute", span, vec![named(name)]);
                self.bound(*expression, id);
            } else {
                plain(&mut self.tree, name, key.unwrap_or(at));
            }
        }
        if is_first {
            plain(&mut self.tree, directive.to_owned(), at);
        }
    }

    fn binding(&mut self, binding: &Binding<'_, 'a>, parent: TreeId) {
        let Binding { attribute, role, name, .. } = binding;
        let span = attribute.span();
        let value = attribute.value.map(|value| value.span);
        let place = value.unwrap_or(Span::empty(attribute.name.start));
        let named = |name: &str| ("name", Value::Text(name.to_owned()));
        match role {
            Role::Text => return self.text_attribute(name, attribute, parent),
            Role::Output => {
                let (target, name) = match name.split_once(':') {
                    Some((target, name)) => (Value::Text(target.to_owned()), name),
                    None => (Value::Null, *name),
                };
                // `(@fade.done)` is the event `fade` in its phase `done`
                let name = name
                    .strip_prefix('@')
                    .map_or(name, |name| name.split_once('.').map_or(name, |(name, _phase)| name));
                let values = vec![named(name), ("target", target)];
                let id = self.tree.push(Some(parent), "BoundEvent", span, values);
                return self.bound(place, id);
            }
            _ => {}
        }
        let name = match name.split_once(':') {
            Some((namespace, name)) if *role == Role::Attribute => format!(":{namespace}:{name}"),
            _ => (*name).to_owned(),
        };
        let id = self.tree.push(Some(parent), "BoundAttribute", span, vec![named(&name)]);
        if let AttributeKind::Angular(AngularAttribute::Interpolation(all)) = &attribute.kind {
            let expressions = all.iter().map(|it| it.expression).collect::<Vec<_>>();
            self.interpolations(place, &expressions, id);
        } else if *role == Role::Animation && value.is_none() {
            let id = self.tree.push(Some(id), "ASTWithSource", place, Vec::new());
            self.tree.push(Some(id), "LiteralPrimitive", place, Vec::new());
        } else {
            self.bound(place, id);
        }
        if *role == Role::TwoWay {
            let values = vec![named(&format!("{name}Change")), ("target", Value::Null)];
            let id = self.tree.push(Some(parent), "BoundEvent", span, values);
            self.bound(place, id);
        }
    }

    /// Returns the place of its children.
    fn block(&mut self, block: &AngularBlock<'a>, around: usize, place: Place) -> Option<Place> {
        let open = self.open_blocks.get(around).copied().flatten();
        let of_block = |id| Some(Place { parent: id, is_plain: false, is_switch: false });
        let span = block.open;
        let mut push = |parent, kind| self.tree.push(Some(parent), kind, span, Vec::new());
        // The block to continue and the node for this one
        let (group, id) = match (block.kind, open.filter(|_| block.connected)) {
            (AngularBlockKind::If, _) => {
                let group = push(place.parent, "IfBlock");
                (group, push(group, "IfBlockBranch"))
            }
            (AngularBlockKind::ElseIf | AngularBlockKind::Else, Some(group)) => {
                (group, push(group, "IfBlockBranch"))
            }
            (AngularBlockKind::For, _) => {
                let id = push(place.parent, "ForLoopBlock");
                (id, id)
            }
            (AngularBlockKind::Empty, Some(group)) => (group, push(group, "ForLoopBlockEmpty")),
            (AngularBlockKind::Defer, _) => {
                let id = push(place.parent, "DeferredBlock");
                (id, id)
            }
            (AngularBlockKind::Placeholder, Some(group)) => {
                (group, push(group, "DeferredBlockPlaceholder"))
            }
            (AngularBlockKind::Loading, Some(group)) => {
                (group, push(group, "DeferredBlockLoading"))
            }
            (AngularBlockKind::Error, Some(group)) => {
                let is_boundary =
                    self.tree.nodes.get(group).is_some_and(|it| it.kind == "BoundaryBlock");
                let kind = if is_boundary { "BoundaryErrorBlock" } else { "DeferredBlockError" };
                (group, self.tree.push(Some(group), kind, span, Vec::new()))
            }
            (AngularBlockKind::Boundary, _) => {
                let id = push(place.parent, "BoundaryBlock");
                (id, id)
            }
            (AngularBlockKind::Switch, _) => {
                let id = push(place.parent, "SwitchBlock");
                if let Some(open) = self.open_blocks.get_mut(around) {
                    *open = None;
                }
                self.parameters(block, id);
                return Some(Place { parent: id, is_plain: false, is_switch: true });
            }
            (AngularBlockKind::Case | AngularBlockKind::Default, _) if place.is_switch => {
                let group = match open {
                    Some(group) => group,
                    None => push(place.parent, "SwitchBlockCaseGroup"),
                };
                let id = push(group, "SwitchBlockCase");
                self.parameters(block, id);
                // A case without a body shares the one of the next
                let is_open = block.close.is_none();
                if let Some(open) = self.open_blocks.get_mut(around) {
                    *open = is_open.then_some(group);
                }
                return of_block(group);
            }
            _ => return None,
        };
        if let Some(open) = self.open_blocks.get_mut(around) {
            *open = Some(group);
        }
        self.parameters(block, id);
        of_block(id)
    }

    /// The expressions of a block.
    fn parameters(&mut self, block: &AngularBlock<'a>, id: TreeId) {
        for (index, parameter) in block.parameters.iter().enumerate() {
            match &parameter.kind {
                AngularBlockParameterKind::ForOf { expression, .. }
                | AngularBlockParameterKind::Track { expression, .. } => {
                    self.bound(*expression, id);
                }
                AngularBlockParameterKind::When { expression, .. } => {
                    let triggers = self.tree.push(Some(id), "Object", None, Vec::new());
                    let trigger = self.tree.push(
                        Some(triggers),
                        "BoundDeferredTrigger",
                        parameter.span,
                        Vec::new(),
                    );
                    self.bound(*expression, trigger);
                }
                AngularBlockParameterKind::Plain(_) => {
                    let has_expression = match block.kind {
                        AngularBlockKind::If
                        | AngularBlockKind::ElseIf
                        | AngularBlockKind::Switch
                        | AngularBlockKind::Case => index == 0,
                        AngularBlockKind::Error => {
                            self.context.text(parameter.span).starts_with("when")
                        }
                        _ => false,
                    };
                    if has_expression && block.kind == AngularBlockKind::Error {
                        self.expressions(parameter.span, id);
                    } else if has_expression {
                        self.bound(parameter.span, id);
                    }
                }
                _ => {}
            }
        }
    }
}

/// Whether Angular leaves an element out of its tree: scripts, and the styles it bundles.
fn is_dropped(element: &Element<'_>, context: &Context<'_, '_>) -> bool {
    let value = |name: &str| {
        let mut attributes = element.attributes.iter();
        let attribute = attributes.find(|it| context.text(it.name).eq_ignore_ascii_case(name))?;
        Some(context.text(attribute.value?.span))
    };
    match element_name(element, context).to_ascii_lowercase().as_str() {
        "script" | "style" => true,
        "link" => {
            value("rel") == Some("stylesheet")
                && value("href").is_some_and(|url| {
                    let scheme = url
                        .split_once(':')
                        .map(|(scheme, _)| scheme)
                        .filter(|scheme| !scheme.is_empty() && !scheme.contains(['/', '?', '#']));
                    !url.is_empty()
                        && !url.starts_with('/')
                        && scheme.is_none_or(|scheme| matches!(scheme, "package" | "asset"))
                })
        }
        _ => false,
    }
}
