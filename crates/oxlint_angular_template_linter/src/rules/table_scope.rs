use oxlint_angular_template_syntax::ast::Element;

use super::elements;
use crate::{Context, Rule};

/// `scope` on something other than a `<th>`.
#[derive(Debug)]
pub(crate) struct TableScope;

impl Rule for TableScope {
    fn is_local(&self) -> bool {
        true
    }

    fn check_element<'a>(&self, element: &Element<'a>, context: &mut Context<'_, 'a>) {
        let Some(tag) = elements::dom_name(element, context) else { return };
        // Components have inputs of their own called `scope`
        let is_known = elements::is_dom_element(tag)
            || (!tag.bytes().any(|byte| byte.is_ascii_lowercase())
                && elements::is_dom_element(&tag.to_ascii_lowercase()));
        if !is_known || element.key == "th" {
            return;
        }
        for binding in elements::bindings(element, context) {
            if binding.name == "scope" {
                context.report(
                    binding.attribute.span(),
                    "The `scope` attribute should only be on the `<th>` element",
                    "Make the cell a `<th>`, or remove `scope`",
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    // The valid and invalid cases of angular-eslint 22.9.0
    use crate::rules::tests::{assert_valid, invalid, only};

    #[test]
    fn accepts() {
        assert_valid(
            &only("table-scope", ""),
            &[
                "<th></th>",
                r#"<th scope="col"></th>"#,
                r#"<th [scope]="'col'"></th>"#,
                r#"<th [attr.scope]="scope"></th>"#,
                r#"<div Scope="col"></div>"#,
                r#"<button [appscope]="col"></button>"#,
                "<app-table scope></app-table>",
                r#"<app-row [scope]="row"></app-row>"#,
            ],
        );
    }

    #[test]
    fn reports() {
        insta::assert_snapshot!(invalid(
            &only("table-scope", ""),
            &[
                "
        {{ test }}<div scope></div>
      ",
                r#"
        <div [attr.scope]="scope"></div><p></p>
      "#,
                r#"
        <DIV [attr.scope]="scope"></DIV><P></P>
      "#,
            ],
        ));
    }
}
