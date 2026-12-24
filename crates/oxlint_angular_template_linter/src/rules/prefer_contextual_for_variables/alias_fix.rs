//! Removes an alias of a `@for` variable, and reads the variable where the alias was read.

use oxc_ast::ast::{BindingIdentifier, IdentifierReference, ObjectProperty};
use oxc_ast_visit::{Visit, walk};
use oxlint_angular_template_syntax::{
    Code, Span,
    ast::{AngularAttribute, AttributeKind, NodeKind},
};

use super::ForLoop;
use crate::{Context, Edit, Fix};

/// `None` when some read of the alias cannot be rewritten for sure.
pub(super) fn remove(
    context: &Context<'_, '_>,
    each: &ForLoop<'_, '_>,
    index: usize,
) -> Option<Fix> {
    let alias = each.aliases.get(index)?;
    let name = context.text(alias.name);
    let variable = context.text(alias.value);
    let template = context.template;
    let is_hidden = template.rejected.iter().any(|it| overlaps(*it, each.span));
    if is_hidden || is_declared_again(context, each, name) {
        return None;
    }

    let mut edits = vec![Edit::new(declaration(context, each, index)?, "")];
    for code in template.codes.iter().filter(|code| overlaps(code.span, each.span)) {
        let mut reads = Reads { name, variable, code, edits: &mut edits, is_shadowed: false };
        reads.visit_expression(code.expression());
        if reads.is_shadowed {
            return None;
        }
    }
    // `track` only has `$index`, and the variables do not exist in `@empty`
    let is_out_of_reach = edits.iter().skip(1).any(|edit| {
        let is_outside = edit.span.start < each.body.start || edit.span.end > each.body.end;
        is_outside && (variable != "$index" || edit.span.start > each.body.end)
    });
    if is_out_of_reach {
        return None;
    }
    edits.sort_by_key(|edit| edit.span.start);
    Some(Fix(edits))
}

fn overlaps(a: Span, b: Span) -> bool {
    a.start < b.end && b.start < a.end
}

/// Whether something else in the loop takes the name of the alias.
fn is_declared_again(context: &Context<'_, '_>, each: &ForLoop<'_, '_>, name: &str) -> bool {
    let nodes = context.template.root.nodes.iter();
    nodes.filter(|node| overlaps(node.span, each.body)).any(|node| match &node.kind {
        NodeKind::AngularLetDeclaration(declaration) => context.text(declaration.name) == name,
        NodeKind::Element(element) => element.attributes.iter().any(|attribute| {
            let written = context.text(attribute.name);
            let is_named = written.strip_prefix('#').or_else(|| written.strip_prefix("let-"));
            let is_in_microsyntax =
                matches!(attribute.kind, AttributeKind::Angular(AngularAttribute::Template(_)))
                    && attribute.value.is_some_and(|value| {
                        let mut words = context.text(value.span).split([' ', ';', '=', '\n']);
                        words.any(|word| word == name)
                    });
            is_named == Some(name) || is_in_microsyntax
        }),
        _ => false,
    })
}

/// What to delete for the alias at `index`, with the `let`, `,` or `;` that goes with it.
fn declaration(context: &Context<'_, '_>, each: &ForLoop<'_, '_>, index: usize) -> Option<Span> {
    let alias = each.aliases.get(index)?;
    let source = context.template.source;
    let (start, end) = (alias.name.start as usize, alias.value.end as usize);
    let before = source.get(..start)?;
    let after = source.get(end..)?;
    let keyword = before.rfind("let")?;
    let has_own_let = !before.get(keyword..)?.contains(',') && !after.trim_start().starts_with(',');
    let (start, end) = if each.aliases.len() == 1 || has_own_let {
        (before.get(..keyword)?.rfind(';').unwrap_or(keyword), end)
    } else if index == 0 {
        let rest = after.trim_start().strip_prefix(',')?.trim_start();
        (start, source.len() - rest.len())
    } else {
        (before.rfind(',')?, end)
    };
    Some(Span::new(u32::try_from(start).ok()?, u32::try_from(end).ok()?))
}

/// The edits for the reads of the alias in one piece of code.
struct Reads<'v, 'a> {
    name: &'v str,
    variable: &'v str,
    code: &'v Code<'a>,
    edits: &'v mut Vec<Edit>,
    is_shadowed: bool,
}

impl<'a> Visit<'a> for Reads<'_, 'a> {
    fn visit_identifier_reference(&mut self, identifier: &IdentifierReference<'a>) {
        if identifier.name == self.name {
            let span = self.code.source_span(identifier.span);
            self.edits.push(Edit::new(span, self.variable));
        }
    }

    fn visit_binding_identifier(&mut self, identifier: &BindingIdentifier<'a>) {
        self.is_shadowed |= identifier.name == self.name;
    }

    fn visit_object_property(&mut self, property: &ObjectProperty<'a>) {
        if property.shorthand && property.key.is_specific_static_name(self.name) {
            // `{ i }` keeps its key
            let span = self.code.source_span(property.span);
            self.edits.push(Edit::new(span, format!("{}: {}", self.name, self.variable)));
        } else {
            walk::walk_object_property(self, property);
        }
    }
}
