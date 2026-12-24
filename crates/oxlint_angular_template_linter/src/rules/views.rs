//! The views Angular's compiler makes of a template, and the names each one declares.

use std::collections::HashSet;

use oxlint_angular_template_syntax::{
    Span, Template,
    ast::{
        AngularAttribute, AngularBlock, AngularBlockKind, AngularBlockParameterKind,
        AngularTemplateBinding, AttributeKind, Element, NodeKind,
    },
};

/// The index of a view in [`Views::views`].
pub(super) type ViewId = usize;

const ROOT: ViewId = 0;

#[derive(Default)]
struct View<'a> {
    parent: Option<ViewId>,
    locals: HashSet<&'a str>,
}

/// Where code is, and the view that runs it.
#[derive(Clone, Copy)]
pub(super) struct Site {
    pub(super) span: Span,
    pub(super) view: ViewId,
    /// The view of the `@error` this is the `when` of: its variables are readable here too.
    pub(super) error_view: Option<ViewId>,
}

pub(super) struct Views<'a> {
    views: Vec<View<'a>>,
    /// In order, and apart.
    pub(super) sites: Vec<Site>,
}

impl<'a> Views<'a> {
    pub(super) fn new(template: &Template<'a>) -> Self {
        let mut views = Self { views: vec![View::default()], sites: Vec::new() };
        let nodes = &template.root.nodes;
        // The view of the children of each node. Nodes come after their parent
        let mut views_of_children = Vec::<ViewId>::with_capacity(nodes.len());
        for node in nodes {
            let parent = node.parent.and_then(|parent| views_of_children.get(parent.index()));
            let view = parent.copied().unwrap_or(ROOT);
            views_of_children.push(match &node.kind {
                NodeKind::Interpolation(_) => {
                    views.site(node.span, view, None);
                    view
                }
                NodeKind::AngularLetDeclaration(declaration) => {
                    views.declare(view, declaration.name.slice(template.source));
                    views.site(declaration.value, view, None);
                    view
                }
                NodeKind::Element(element) => views.element(template.source, element, view),
                NodeKind::AngularBlock(block) => views.block(template.source, block, view),
                _ => view,
            });
        }
        views
    }

    /// Whether `view`, not counting the ones around it, declares `name`.
    pub(super) fn declares(&self, view: ViewId, name: &str) -> bool {
        self.views.get(view).is_some_and(|view| view.locals.contains(name))
    }

    /// Whether `name` is a variable of the template in `view`, and not a property of the component.
    pub(super) fn has_local(&self, view: ViewId, name: &str) -> bool {
        let parent = |view: &ViewId| self.views.get(*view).and_then(|view| view.parent);
        std::iter::successors(Some(view), parent).any(|view| self.declares(view, name))
    }

    fn add(&mut self, parent: ViewId) -> ViewId {
        self.views.push(View { parent: Some(parent), locals: HashSet::new() });
        self.views.len() - 1
    }

    fn declare(&mut self, view: ViewId, name: &'a str) {
        if let Some(view) = self.views.get_mut(view) {
            view.locals.insert(name);
        }
    }

    fn site(&mut self, span: Span, view: ViewId, error_view: Option<ViewId>) {
        self.sites.push(Site { span, view, error_view });
    }

    /// Returns the view of its children.
    fn element(&mut self, source: &'a str, element: &Element<'a>, around: ViewId) -> ViewId {
        let has_directive = element.attributes.iter().any(|attribute| {
            matches!(attribute.kind, AttributeKind::Angular(AngularAttribute::Template(_)))
        });
        // `*ngIf` puts the element in a template of its own
        let own = if has_directive { self.add(around) } else { around };
        let of_children = match element.key {
            "ng-template" | "ng-content" => self.add(own),
            _ => own,
        };
        for attribute in &element.attributes {
            let name = attribute.name.slice(source);
            if let AttributeKind::Plain = attribute.kind {
                if let Some(name) = name.strip_prefix('#').or_else(|| name.strip_prefix("ref-")) {
                    self.declare(own, name);
                } else if let Some(name) = name.strip_prefix("let-") {
                    self.declare(of_children, name);
                }
            }
            let is_directive = if let AttributeKind::Angular(AngularAttribute::Template(bindings)) =
                &attribute.kind
            {
                for binding in bindings.iter().flat_map(|bindings| bindings.iter()) {
                    let variable = match binding {
                        AngularTemplateBinding::Expression { alias, .. } => *alias,
                        AngularTemplateBinding::Let { name, .. } => Some(*name),
                        AngularTemplateBinding::As { alias, .. } => Some(*alias),
                    };
                    if let Some(variable) = variable {
                        self.declare(own, variable.slice(source));
                    }
                }
                true
            } else {
                false
            };
            if let Some(value) = attribute.value {
                self.site(value.span, if is_directive { around } else { own }, None);
            }
        }
        of_children
    }

    /// Returns the view of its children.
    fn block(&mut self, source: &'a str, block: &AngularBlock<'a>, around: ViewId) -> ViewId {
        if matches!(block.kind, AngularBlockKind::Switch | AngularBlockKind::Unknown) {
            for parameter in &block.parameters {
                self.site(parameter.span, around, None);
            }
            return around;
        }
        let inside = self.add(around);
        let implicit: &[&str] = match block.kind {
            AngularBlockKind::For => &["$index", "$count", "$first", "$last", "$even", "$odd"],
            AngularBlockKind::Error => &["$error", "$reset"],
            _ => &[],
        };
        for name in implicit {
            self.declare(inside, name);
        }
        for parameter in &block.parameters {
            match &parameter.kind {
                AngularBlockParameterKind::ForOf { item, .. } => {
                    self.declare(inside, item.slice(source));
                }
                AngularBlockParameterKind::Let(variables) => {
                    for variable in variables {
                        self.declare(inside, variable.name.slice(source));
                    }
                }
                AngularBlockParameterKind::As { alias, .. } => {
                    self.declare(inside, alias.slice(source));
                }
                // The parser only splits those of `@for`, `@if` and `@defer`
                AngularBlockParameterKind::Plain(_) => {
                    if let Some(variables) = parameter.span.slice(source).strip_prefix("let ") {
                        for variable in variables.split(',') {
                            let name = variable.split_once('=').map_or(variable, |(name, _)| name);
                            self.declare(inside, name.trim());
                        }
                    }
                }
                _ => {}
            }
            let error_view = (block.kind == AngularBlockKind::Error).then_some(inside);
            self.site(parameter.span, around, error_view);
        }
        inside
    }
}
