use oxlint_angular_template_syntax::ast::{NodeId, NodeKind};

use super::{Options, elements, known_options, names};
use crate::{Context, Rule};

/// Attributes and inputs that give an element its content.
const CONTENT_ATTRIBUTES: [&str; 7] =
    ["aria-label", "innerHtml", "innerHTML", "innerText", "outerHTML", "textContent", "title"];
const HELP: &str = "Put text in it, or name it with `aria-label`";

/// An empty link, button or heading.
#[derive(Debug)]
pub(crate) struct ElementsContent {
    /// More attributes and inputs that give content.
    allowed: Vec<String>,
}

impl ElementsContent {
    pub(crate) fn new(options: &Options) -> Result<Self, String> {
        const OPTION: &str = "allowList";
        known_options(options, &[OPTION])?;
        Ok(Self { allowed: names(options, OPTION)? })
    }
}

impl Rule for ElementsContent {
    fn check_template(&self, context: &mut Context<'_, '_>) {
        let template = context.template;
        let hidden = elements::hidden_from_screen_reader(context);
        for (id, element) in elements::elements(template) {
            let Some(name) = elements::dom_name(element, context) else { continue };
            if !matches!(element.key, "a" | "button" | "h1" | "h2" | "h3" | "h4" | "h5" | "h6")
                || has_children(id, context)
                || elements::is_marked(&hidden, id)
            {
                continue;
            }
            let bindings = elements::bindings(element, context);
            let gives_content = |name: &str| {
                CONTENT_ATTRIBUTES.contains(&name) || self.allowed.iter().any(|it| it == name)
            };
            if !bindings.iter().any(|binding| gives_content(binding.name)) {
                let message = format!("<{name}> should have content");
                context.report(element.start_tag, message, HELP);
            }
        }
    }
}

/// angular-eslint keeps blank text, and drops comments.
fn has_children(id: NodeId, context: &Context<'_, '_>) -> bool {
    let mut children = context.template.root.children(id);
    children.any(|(_, node)| !matches!(node.kind, NodeKind::Comment(_)))
}

#[cfg(test)]
mod tests {
    // The valid and invalid cases of angular-eslint 22.9.0
    use crate::rules::tests::{assert_valid, invalid, only};

    #[test]
    fn accepts_1() {
        assert_valid(
            &only("elements-content", ""),
            &[
                r#"
    <h1>Heading Content!</h1>
    <h2><app-content></app-content></h2>
    <h3 [innerHtml]="dangerouslySetHTML"></h3>
    <h4 [innerText]="text"></h4>
    <a>Anchor Content!</a>
    <a><app-content></app-content></a>
    <a [innerHTML]="dangerouslySetHTML"></a>
    <a [innerText]="text"></a>
    <a [outerHTML]="text"></a>
    <a [textContent]="text"></a>
    <a aria-hidden></a>
    <button [attr.aria-hidden]="true"></button>
    <button [textContent]="dynamicText"></button>
    <h5 [attr.aria-label]="text"></h5>
    <h6 title="text"></h6>
  "#,
                "<A>Anchor Content!</A>",
            ],
        );
    }

    #[test]
    fn accepts_2() {
        assert_valid(
            &only("elements-content", r#", {"allowList":["appTooltipLabel","ariaLabel"]}"#),
            &[r#"
      <button appTooltipLabel="directive adds aria-label"></button>
      <button [appTooltipLabel]="label"></button>
      <h1 ariaLabel="Important Content"></h1>
      <a [ariaLabel]="label"></a>
    "#],
        );
    }

    #[test]
    fn reports_1() {
        insta::assert_snapshot!(invalid(
            &only("elements-content", ""),
            &[
                r#"
        <h1 class="size-1"></h1>
      "#,
                r#"
        <H1 class="size-1"></H1>
      "#,
                r##"
        <a href="#" [routerLink]="['route1']"></a>
      "##,
                "
        <button></button>
      ",
            ],
        ));
    }

    #[test]
    fn reports_2() {
        insta::assert_snapshot!(invalid(
            &only("elements-content", r#", {"allowList":["aria-labelledby"]}"#),
            &[r#"
        <button [ariaLabelledBy]="label"></button>
      "#,],
        ));
    }
}
