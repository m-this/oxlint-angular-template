use oxlint_angular_template_syntax::{
    Span,
    ast::{AngularAttribute, AngularTemplateBinding, AttributeKind, Element},
};

use crate::{Context, Rule};

/// `*ngIf`, `*ngFor` and `ngSwitch`, which `@if`, `@for` and `@switch` replace.
#[derive(Debug)]
pub(crate) struct PreferControlFlow;

impl Rule for PreferControlFlow {
    fn is_local(&self) -> bool {
        true
    }

    fn check_element<'a>(&self, element: &Element<'a>, context: &mut Context<'_, 'a>) {
        for attribute in &element.attributes {
            let AttributeKind::Angular(kind) = &attribute.kind else { continue };
            let target = kind.target(attribute.name);
            let name = context.text(target);
            match kind {
                AngularAttribute::Property(..) => report(name, attribute.span(), context),
                AngularAttribute::Template(Some(bindings)) => {
                    for binding in bindings.iter() {
                        let AngularTemplateBinding::Expression {
                            key,
                            expression: Some(expression),
                            ..
                        } = binding
                        else {
                            continue;
                        };
                        match key {
                            None => report(name, Span::new(target.start, expression.end), context),
                            // `of items` of `*ngFor` binds `ngForOf`
                            Some(key) if name == "ngFor" && context.text(*key) == "of" => {
                                report("ngForOf", Span::new(key.start, expression.end), context);
                            }
                            Some(_) => {}
                        }
                    }
                }
                _ => {}
            }
        }
    }
}

fn report(input: &str, span: Span, context: &mut Context<'_, '_>) {
    let help = match input {
        "ngIf" => "Use `@if`",
        "ngForOf" => "Use `@for`",
        "ngSwitch" => "Use `@switch`",
        _ => return,
    };
    let message = format!("Use built-in control flow instead of directive {input}.");
    context.report(span, message, help);
}
