use oxlint_angular_template_syntax::{
    Span,
    ast::{AngularBlockKind, NodeKind},
};

use crate::{Context, Rule};

/// `@switch` without `@default`, which renders nothing for a value no `@case` has.
#[derive(Debug)]
pub(crate) struct RequireSwitchDefault;

impl Rule for RequireSwitchDefault {
    fn check_template(&self, context: &mut Context<'_, '_>) {
        let template = context.template;
        for (id, block) in template.blocks() {
            if block.kind != AngularBlockKind::Switch {
                continue;
            }
            let has_default = template.root.children(id).any(|(_, child)| {
                matches!(&child.kind, NodeKind::AngularBlock(case) if matches!(
                    case.kind,
                    AngularBlockKind::Default | AngularBlockKind::DefaultNever
                ))
            });
            if !has_default {
                context.report(
                    Span::new(block.open.start, block.name.end),
                    "Switch should have a default block. Add `@default { ... }`, or `@default never` to enforce a compile-time exhaustive switch.",
                    "Without it, nothing is rendered for a value that no `@case` has",
                );
            }
        }
    }
}
