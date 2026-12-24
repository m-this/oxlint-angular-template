use std::collections::HashSet;

use oxlint_angular_template_syntax::ast::Element;
use serde_json::Value as Json;

use super::{
    Options,
    elements::{self, Value},
    flag, known_options, names,
};
use crate::{Context, Rule};

const CONTROLS: [&str; 6] = ["input", "meter", "output", "progress", "select", "textarea"];
const HELP: &str = "Put the control inside the label, or point to its `id` with `for`";

#[derive(Debug)]
struct LabelComponent {
    selector: String,
    /// The inputs that name the control.
    inputs: Vec<String>,
}

/// A label that names no control.
#[derive(Debug)]
pub(crate) struct LabelHasAssociatedControl {
    controls: Vec<String>,
    labels: Vec<LabelComponent>,
    /// Whether the control named by `for` must be in the template.
    check_ids: bool,
}

impl LabelHasAssociatedControl {
    pub(crate) fn new(options: &Options) -> Result<Self, String> {
        const CHECK_IDS: &str = "checkIds";
        const CONTROL_COMPONENTS: &str = "controlComponents";
        const LABEL_COMPONENTS: &str = "labelComponents";
        known_options(options, &[CHECK_IDS, CONTROL_COMPONENTS, LABEL_COMPONENTS])?;
        let mut controls = names(options, CONTROL_COMPONENTS)?;
        controls.extend(CONTROLS.map(str::to_owned));
        let mut labels = vec![LabelComponent {
            selector: "label".to_owned(),
            inputs: vec!["for".to_owned(), "htmlFor".to_owned()],
        }];
        let invalid =
            || format!("\"{LABEL_COMPONENTS}\" must be an array of {{ \"selector\", \"inputs\" }}");
        if let Some(components) = options.get(LABEL_COMPONENTS) {
            for component in components.as_array().ok_or_else(invalid)? {
                let component = component.as_object().ok_or_else(invalid)?;
                known_options(component, &["selector", "inputs"])?;
                let selector = component.get("selector").and_then(Json::as_str);
                let selector = selector.ok_or_else(invalid)?.to_owned();
                let inputs = names(component, "inputs")?;
                labels.retain(|label| label.selector != selector);
                labels.push(LabelComponent { selector, inputs });
            }
        }
        Ok(Self { controls, labels, check_ids: flag(options, CHECK_IDS, false)? })
    }

    fn is_control(&self, tag: &str) -> bool {
        self.controls.iter().any(|control| control == tag)
    }

    /// For each node, whether it holds a control, through elements only: one in a block or behind
    /// `*ngIf` is not found. In one pass: children come after their parents.
    fn holders(&self, context: &Context<'_, '_>) -> Vec<bool> {
        let nodes = &context.template.root.nodes;
        let mut holds = vec![false; nodes.len()];
        for (index, node) in nodes.iter().enumerate().rev() {
            let Some(element) = elements::element(&node.kind) else { continue };
            let is_templated = element
                .attributes
                .iter()
                .any(|attribute| context.text(attribute.name).starts_with('*'));
            let is_found = holds.get(index).copied().unwrap_or(false)
                || self.is_control(context.text(element.name));
            let parent = node.parent.and_then(|parent| holds.get_mut(parent.index()));
            if let Some(parent) = parent
                && is_found
                && !is_templated
            {
                *parent = true;
            }
        }
        holds
    }

    /// The `id`s written as is on the controls.
    fn control_ids<'a>(&self, context: &Context<'_, 'a>) -> HashSet<&'a str> {
        let controls = elements::elements(context.template).filter(|(_, element)| {
            self.is_control(&context.text(element.name).to_ascii_lowercase())
        });
        let ids = controls.flat_map(|(_, element)| elements::bindings(element, context));
        let ids = ids.filter(|binding| binding.name == "id");
        ids.filter_map(|binding| match elements::value(&binding, context) {
            Value::Text(id) => Some(id),
            _ => None,
        })
        .collect()
    }

    /// Whether an input of the label names its control.
    fn names_a_control<'a>(
        &self,
        label: &LabelComponent,
        element: &Element<'a>,
        context: &Context<'_, 'a>,
        ids: &HashSet<&str>,
    ) -> bool {
        let bindings = elements::bindings(element, context);
        let named = label
            .inputs
            .iter()
            .find_map(|input| bindings.iter().rev().find(|binding| binding.name == input));
        match named {
            None => false,
            Some(_) if !self.check_ids => true,
            // Only an `id` written as is can be found
            Some(binding) => matches!(
                elements::value(binding, context),
                Value::Text(id) if !binding.is_input && ids.contains(id)
            ),
        }
    }
}

impl Rule for LabelHasAssociatedControl {
    fn check_template(&self, context: &mut Context<'_, '_>) {
        let template = context.template;
        let holders = self.holders(context);
        let ids = self.control_ids(context);
        for (id, element) in elements::elements(template) {
            let tag = context.text(element.name).to_ascii_lowercase();
            let Some(label) = self.labels.iter().find(|label| label.selector == tag) else {
                continue;
            };
            if !self.names_a_control(label, element, context, &ids)
                && !elements::is_marked(&holders, id)
            {
                context.report(
                    element.start_tag,
                    "A label component must be associated with a form element",
                    HELP,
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
    fn accepts_1() {
        assert_valid(
            &only("label-has-associated-control", ""),
            &[
                r#"
    <ng-container *ngFor="let item of items; index as index">
      <label for="item-{{index}}">Label #{{index}</label>
      <input id="item-{{index}}" [(ngModel)]="item.name">
    </ng-container>
    <label for="id"></label>
    <label for="{{id}}"></label>
    <label [attr.for]="id"></label>
    <label [htmlFor]="id"></label>
    "#,
                r#"<LABEL for="id"></LABEL>"#,
            ],
        );
    }

    #[test]
    fn accepts_2() {
        assert_valid(
            &only(
                "label-has-associated-control",
                r#", {"controlComponents":["my-custom-control"],"labelComponents":[{"inputs":["for","htmlFor","myCustomFor"],"selector":"label"}]}"#,
            ),
            &[r#"
      <label [myCustomFor]="customId">Label</label>
      <my-custom-control [id]="customId"></my-custom-control>
    "#],
        );
    }

    #[test]
    fn accepts_3() {
        assert_valid(
            &only(
                "label-has-associated-control",
                r#", {"controlComponents":["app-input"],"labelComponents":[{"inputs":["id"],"selector":"app-label"}]}"#,
            ),
            &[
                r#"
      <app-label id="name"></app-label>
      <app-label id="{{name}}"></app-label>
      <app-label [id]="name"></app-label>
      <label [htmlFor]="id"></label>
      "#,
                r#"
      <label><input type="radio"></label>
      <label><meter></meter></label>
      <label><output></output></label>
      <label><progress></progress></label>
      <label><select><option>1</option></select></label>
      <label><textarea></textarea></label>
      <a-label><input></a-label>
      <label>
        Label
        <input>
      </label>
      <label>
        Label
        <span><input></span>
      </label>
      <app-label>
        <span>
          <app-input></app-input>
        </span>
      </app-label>
      "#,
            ],
        );
    }

    #[test]
    fn accepts_4() {
        assert_valid(
            &only("label-has-associated-control", r#", {"checkIds":true}"#),
            &[r#"
      <input type="radio" id="id"/>
      <label for="id"></label>
      "#],
        );
    }

    #[test]
    fn reports_1() {
        insta::assert_snapshot!(invalid(
            &only("label-has-associated-control", ""),
            &[
                "
        <label>Label</label>
      ",
                "
        <LABEL>Label</LABEL>
      ",
            ],
        ));
    }

    #[test]
    fn reports_2() {
        insta::assert_snapshot!(invalid(
            &only("label-has-associated-control", r#", {"checkIds":true}"#),
            &[
                r#"
        <label for="id">Label</label>
        <input id="otherId" />
      "#,
                r#"
        <LABEL for="id">Label</LABEL>
        <INPUT id="otherId" />
      "#,
            ],
        ));
    }

    #[test]
    fn reports_3() {
        insta::assert_snapshot!(invalid(
            &only(
                "label-has-associated-control",
                r#", {"labelComponents":[{"inputs":["id"],"selector":"app-label"}]}"#
            ),
            &[r#"
        <app-label anotherAttribute="id"></app-label>
      "#,],
        ));
    }
}
