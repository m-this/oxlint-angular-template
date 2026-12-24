use oxlint_angular_template_syntax::{
    Span,
    ast::{
        AngularAttribute, AngularBlockKind, AngularTemplateBinding, AttributeKind, Element,
        NodeKind,
    },
};
use serde_json::Value;

use super::{
    Options,
    bindings::{Role, bindings},
    known_options, limit,
};
use crate::{Context, Rule};

/// How many `@if`, `@for` and `@case` a template has.
#[derive(Debug)]
pub(crate) struct CyclomaticComplexity {
    complexity_max: u32,
    /// Counts a `@switch` once, whatever its cases.
    is_modified: bool,
}

impl CyclomaticComplexity {
    pub(crate) fn new(options: &Options) -> Result<Self, String> {
        const MAX: &str = "maxComplexity";
        const VARIANT: &str = "variant";
        known_options(options, &[MAX, VARIANT])?;
        let is_modified = match options.get(VARIANT).map(Value::as_str) {
            None | Some(Some("classic")) => false,
            Some(Some("modified")) => true,
            Some(_) => return Err(format!("\"{VARIANT}\" must be \"classic\" or \"modified\"")),
        };
        Ok(Self { complexity_max: limit(options, MAX, 5)?, is_modified })
    }

    fn counts_block(&self, kind: AngularBlockKind) -> bool {
        match kind {
            AngularBlockKind::If | AngularBlockKind::For => true,
            AngularBlockKind::Switch => self.is_modified,
            AngularBlockKind::Case | AngularBlockKind::Default => !self.is_modified,
            _ => false,
        }
    }

    fn counts_input(&self, name: &str) -> bool {
        match name {
            "ngIf" | "ngForOf" => true,
            "ngSwitch" => self.is_modified,
            "ngSwitchCase" => !self.is_modified,
            _ => false,
        }
    }

    /// The directives of an element that count.
    fn directives(&self, element: &Element<'_>, context: &Context<'_, '_>, found: &mut Vec<Span>) {
        for attribute in &element.attributes {
            let AttributeKind::Angular(kind @ AngularAttribute::Template(parts)) = &attribute.kind
            else {
                continue;
            };
            let name = context.text(kind.target(attribute.name));
            let is_list = parts.iter().flat_map(|parts| parts.iter()).any(|part| {
                matches!(part, AngularTemplateBinding::Expression { key: Some(key), .. } if name == "ngFor" && context.text(*key) == "of")
            });
            if is_list
                || (name != "ngForOf" && self.counts_input(name))
                || (name == "ngSwitchDefault" && !self.is_modified)
            {
                found.push(Span::new(kind.target(attribute.name).start, attribute.span().end));
            }
        }
        for binding in bindings(element, context) {
            let counts = match binding.role {
                Role::Output => false,
                Role::Text => binding.name == "ngSwitchDefault" && !self.is_modified,
                _ => self.counts_input(binding.name),
            };
            if counts {
                found.push(binding.attribute.span());
            }
        }
    }
}

impl Rule for CyclomaticComplexity {
    fn check_template(&self, context: &mut Context<'_, '_>) {
        let mut found = Vec::new();
        for node in &context.template.root.nodes {
            match &node.kind {
                NodeKind::AngularBlock(block) if self.counts_block(block.kind) => {
                    found.push(block.open);
                }
                NodeKind::Element(element) => self.directives(element, context, &mut found),
                _ => {}
            }
        }
        for (total, span) in (1_u32..).zip(found) {
            if total > self.complexity_max {
                let limit = self.complexity_max;
                context.report(
                    span,
                    format!("The cyclomatic complexity {total} exceeds the defined limit {limit}"),
                    "Move a part of the template to another component",
                );
            }
        }
    }
}

#[cfg(test)]
#[path = "cyclomatic_complexity_tests.rs"]
mod tests;
