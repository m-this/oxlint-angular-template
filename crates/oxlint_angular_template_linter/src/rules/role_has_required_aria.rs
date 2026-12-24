use oxlint_angular_template_syntax::ast::Element;

use super::{
    aria_tables::{REQUIRED_PROPERTIES, SEMANTIC_ELEMENTS},
    elements::{self, Binding, Value},
};
use crate::{Context, Rule};

/// A `role` without the ARIA properties it cannot do without.
#[derive(Debug)]
pub(crate) struct RoleHasRequiredAria;

impl Rule for RoleHasRequiredAria {
    fn check_template(&self, context: &mut Context<'_, '_>) {
        let template = context.template;
        for (_, element) in elements::elements(template) {
            check(element, context);
        }
    }
}

fn check<'a>(element: &Element<'a>, context: &mut Context<'_, 'a>) {
    let Some(tag) = elements::dom_name(element, context) else { return };
    if !is_known_tag(tag) {
        return;
    }
    let bindings = elements::bindings(element, context);
    for binding in bindings.iter().filter(|it| !it.is_input && it.name == "role") {
        let Value::Text(role) = elements::value(binding, context) else { continue };
        let required = REQUIRED_PROPERTIES.iter().find(|(name, _)| *name == role);
        let Some((_, required)) = required else { continue };
        if is_implied(tag, role, &bindings, context) {
            continue;
        }
        let missing = required
            .iter()
            .filter(|property| !bindings.iter().any(|it| it.name == **property))
            .copied()
            .collect::<Vec<_>>();
        if !missing.is_empty() {
            let message = format!(
                "The {tag} with role=\"{role}\" does not have required ARIA properties: {}",
                missing.join(", ")
            );
            context.report(
                binding.attribute.span(),
                message,
                "Add them, or drop the role for an element that has it by itself",
            );
        }
    }
}

/// Lowercase or uppercase, as angular-eslint's selector reads tags.
fn is_known_tag(tag: &str) -> bool {
    elements::is_dom_element(tag)
        || (!tag.bytes().any(|byte| byte.is_ascii_lowercase())
            && elements::is_dom_element(&tag.to_ascii_lowercase()))
}

/// Whether the element has the role by itself, as `<input type="checkbox">` has.
fn is_implied<'a>(
    tag: &str,
    role: &str,
    bindings: &[Binding<'_, 'a>],
    context: &Context<'_, 'a>,
) -> bool {
    SEMANTIC_ELEMENTS.iter().any(|(schema, roles)| {
        schema.name == tag
            && roles.contains(&role)
            && schema.attributes.iter().all(|&(name, expected)| {
                bindings.iter().any(|binding| {
                    !binding.is_input
                        && binding.name == name
                        && expected.is_some_and(|expected| {
                            elements::value(binding, context) == Value::Text(expected)
                        })
                })
            })
    })
}

#[cfg(test)]
mod tests {
    // The valid and invalid cases of angular-eslint 22.9.0
    use crate::rules::tests::{assert_valid, invalid, only};

    #[test]
    fn accepts() {
        assert_valid(
            &only("role-has-required-aria", ""),
            &[
                r#"<span role="checkbox" aria-checked="false"></span>"#,
                r#"<input type="checkbox" role="switch">"#,
                r#"<span role="heading" aria-level="5"></span>"#,
                r#"<span role="button"></span>"#,
                r#"<app-component [role]="ADMIN"></app-component>"#,
                r#"<summary (click)="onClick()">Foo</summary>"#,
                r#"<summary (click)="onClick()" aria-expanded="false">Bar</summary>"#,
            ],
        );
    }

    #[test]
    fn reports() {
        insta::assert_snapshot!(invalid(
            &only("role-has-required-aria", ""),
            &[
                r#"
        <div role="combobox"></div>
      "#,
                r#"
        <DIV role="combobox"></DIV>
      "#,
            ],
        ));
    }
}
