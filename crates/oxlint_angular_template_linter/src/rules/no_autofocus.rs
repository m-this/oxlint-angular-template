use super::elements;
use crate::{Context, Rule};

/// `autofocus` outside of a `<dialog>`.
#[derive(Debug)]
pub(crate) struct NoAutofocus;

impl Rule for NoAutofocus {
    fn check_template(&self, context: &mut Context<'_, '_>) {
        let template = context.template;
        let in_dialog = elements::within(template, |element| element.key == "dialog");
        for (id, element) in elements::elements(template) {
            if !elements::dom_name(element, context).is_some_and(elements::is_dom_element)
                || elements::is_marked(&in_dialog, id)
            {
                continue;
            }
            for binding in elements::bindings(element, context) {
                if binding.name == "autofocus" {
                    context.report(
                        binding.attribute.span(),
                        "The `autofocus` attribute should not be used, as it reduces usability and accessibility for users",
                        "Remove it, or move the focus from the component when it makes sense",
                    );
                }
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
            &only("no-autofocus", ""),
            &[
                r#"<input type="text">"#,
                "<textarea autoFocus></textarea>",
                r#"<div [autoFocus]="true"></div>"#,
                r#"<button [appautofocus]="false">Click me!</button>"#,
                "<app-drag-drop autofocus></app-drag-drop>",
                r#"<app-textarea [autofocus]="false"></app-textarea>"#,
                "<dialog autofocus></dialog>",
                "<dialog><button autofocus>Close</button></dialog>",
                r#"<dialog><form><input autofocus type="text"></form></dialog>"#,
                r#"<dialog [attr.autofocus]="true"></dialog>"#,
                r#"<dialog><button [attr.autofocus]="true">Close</button></dialog>"#,
                "<dialog><div><button autofocus>Action</button></div></dialog>",
            ],
        );
    }

    #[test]
    fn reports() {
        insta::assert_snapshot!(invalid(
            &only("no-autofocus", ""),
            &[
                "
        <button autofocus>Click me!</button>
      ",
                r#"
        <input [attr.autofocus]="false">
      "#,
                r#"
        <app-test [autofocus]="true"></app-test>
        <select autofocus></select>
      "#,
            ],
        ));
    }
}
