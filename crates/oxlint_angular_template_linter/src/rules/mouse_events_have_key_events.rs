use super::elements;
use crate::{Context, Rule};

const PAIRS: [(&str, &str); 2] = [("mouseout", "blur"), ("mouseover", "focus")];
const GUIDE: &str = "https://www.w3.org/WAI/WCAG21/Understanding/keyboard";
const HELP: &str = "Do for the keyboard focus what is done for the pointer";

/// A `(mouseover)` or `(mouseout)` without its keyboard counterpart.
#[derive(Debug)]
pub(crate) struct MouseEventsHaveKeyEvents;

impl Rule for MouseEventsHaveKeyEvents {
    fn check_template(&self, context: &mut Context<'_, '_>) {
        let template = context.template;
        let events = events_within(context);
        for (id, element) in elements::elements(template) {
            if !elements::dom_name(element, context).is_some_and(elements::is_dom_element) {
                continue;
            }
            let events = events.get(id.index()).copied().unwrap_or_default();
            for (pair, (mouse, key)) in PAIRS.into_iter().enumerate() {
                if events & (1 << (2 * pair)) != 0 && events & (2 << (2 * pair)) == 0 {
                    let message = format!(
                        "`{mouse}` must be accompanied by `{key}` for accessibility ({GUIDE})"
                    );
                    context.report(element.start_tag, message, HELP);
                }
            }
        }
    }
}

/// For each node, the events of [`PAIRS`] it or anything it holds listens to, two bits a pair, as
/// angular-eslint's selector reads them. In one pass: children come after their parents.
fn events_within(context: &Context<'_, '_>) -> Vec<u8> {
    let nodes = &context.template.root.nodes;
    let mut events = vec![0_u8; nodes.len()];
    for (index, node) in nodes.iter().enumerate().rev() {
        let mut own = events.get(index).copied().unwrap_or_default();
        if let Some(element) = elements::element(&node.kind) {
            let outputs = elements::outputs(element, context);
            let names = PAIRS.into_iter().flat_map(|(mouse, key)| [mouse, key]);
            for (bit, name) in names.enumerate() {
                if outputs.iter().any(|output| output == name) {
                    own |= 1 << bit;
                }
            }
        }
        if let Some(slot) = events.get_mut(index) {
            *slot = own;
        }
        let parent = node.parent.and_then(|parent| events.get_mut(parent.index()));
        if let Some(parent) = parent {
            *parent |= own;
        }
    }
    events
}

#[cfg(test)]
mod tests {
    // The valid and invalid cases of angular-eslint 22.9.0
    use crate::rules::tests::{assert_valid, invalid, only};

    #[test]
    fn accepts() {
        assert_valid(
            &only("mouse-events-have-key-events", ""),
            &[
                r#"<app-test (mouseover)="onMouseOver()"></app-test>"#,
                r#"<app-test (mouseout)="onMouseOut()"></app-test>"#,
                r#"<div (mouseover)="onMouseOver()" (focus)="onFocus()"></div>"#,
                r#"<div (mouseout)="onMouseOut()" (blur)="onBlur()"></div>"#,
            ],
        );
    }

    #[test]
    fn reports() {
        insta::assert_snapshot!(invalid(
            &only("mouse-events-have-key-events", ""),
            &[
                r#"
      <div (mouseover)="onMouseOver()"></div>
    "#,
                r#"
      <div (mouseout)="onMouseOut()" (focus)="onFocus()"></div>
    "#,
            ],
        ));
    }
}
