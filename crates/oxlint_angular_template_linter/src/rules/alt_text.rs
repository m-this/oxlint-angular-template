use oxlint_angular_template_syntax::ast::{Element, NodeId, NodeKind};

use super::elements::{self, Value};
use crate::{Context, Rule};

const HELP: &str = "Describe it with `alt`, leaving it empty when the element is decorative";

/// An image, an area, an object or an image button that says nothing to a screen reader.
#[derive(Debug)]
pub(crate) struct AltText;

impl Rule for AltText {
    fn check_template(&self, context: &mut Context<'_, '_>) {
        let template = context.template;
        for (id, element) in elements::elements(template) {
            let Some(name) = elements::dom_name(element, context) else { continue };
            if !has_text_alternative(id, element, context) {
                let message = format!("<{name}/> element must have a text alternative.");
                context.report(element.start_tag, message, HELP);
            }
        }
    }
}

/// True for the elements that need none.
fn has_text_alternative<'a>(id: NodeId, element: &Element<'a>, context: &Context<'_, 'a>) -> bool {
    let bindings = elements::bindings(element, context);
    let has = |names: &[&str]| bindings.iter().any(|binding| names.contains(&binding.name));
    let is_described = || has(&["alt", "aria-label", "aria-labelledby"]);
    match element.key {
        "img" => has(&["alt"]),
        "area" => is_described(),
        "object" => {
            has(&["title", "aria-label", "aria-labelledby"]) || starts_with_text(id, context)
        }
        "input" => {
            elements::value_of(&bindings, "type", context) != Some(Value::Text("image"))
                || is_described()
        }
        _ => true,
    }
}

/// Whether the first child is text, an interpolation or a `@let`.
fn starts_with_text(id: NodeId, context: &Context<'_, '_>) -> bool {
    let first = context.template.root.children(id).find_map(|(_, node)| match &node.kind {
        NodeKind::Comment(_) => None,
        kind => Some(matches!(
            kind,
            NodeKind::Text(_) | NodeKind::Interpolation(_) | NodeKind::AngularLetDeclaration(_)
        )),
    });
    first == Some(true)
}

#[cfg(test)]
mod tests {
    // The valid and invalid cases of angular-eslint 22.9.0
    use crate::rules::tests::{assert_valid, invalid, only};

    #[test]
    fn accepts() {
        assert_valid(
            &only("alt-text", ""),
            &[
                r#"<img src="foo" alt="Foo eating a sandwich.">"#,
                r#"<IMG src="foo" alt="Foo eating a sandwich.">"#,
                r#"<img src="foo" [attr.alt]="altText">"#,
                r#"<img src="foo" [attr.alt]="'Alt Text'">"#,
                r#"<img src="foo" alt="">"#,
                r#"<object aria-label="foo">"#,
                r#"<OBJECT aria-label="foo">"#,
                r#"<object aria-labelledby="id1">"#,
                "<object>Meaningful description</object>",
                r#"<object title="An object">"#,
                r#"<object aria-label="foo" id="bar"></object>"#,
                r#"<area aria-label="foo" />"#,
                r#"<AREA aria-label="foo" />"#,
                r#"<area aria-labelledby="id1" />"#,
                r#"<area alt="This is descriptive!" />"#,
                r#"<area alt="desc" href="path">"#,
                r#"<input type="text">"#,
                r#"<input type="image" alt="This is descriptive!">"#,
                r#"<INPUT type="image" alt="This is descriptive!">"#,
                r#"<input type="image" aria-label="foo">"#,
                r#"<input type="image" aria-labelledby="id1">"#,
                r#"<object [title]="title" [other]="val"></object>"#,
                r#"<object [attr.aria-label]="desc" [custom]="x"></object>"#,
                r#"<area [alt]="altText" [id]="itemId">"#,
                r#"<area [attr.aria-label]="label" [prop]="p">"#,
            ],
        );
    }

    #[test]
    fn reports() {
        insta::assert_snapshot!(invalid(
            &only("alt-text", ""),
            &[
                r#"
        <ng-template>
          <div>
            <img src="foo">
          </div>
        </ng-template>
      "#,
                "
        <object></object>
      ",
                "
        <OBJECT></OBJECT>
      ",
                "
        <area />
      ",
                r#"
        <input type="image">
      "#,
                r#"
        <input [type]="'image'">
      "#,
            ],
        ));
    }
}
