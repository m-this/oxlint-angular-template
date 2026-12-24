use super::{Options, elements, known_options, names};
use crate::{Context, Rule};

const HELP: &str = "Add `tabindex=\"0\"`, or use an element that takes the focus, like `<button>`";

/// An element with a click or key handler that the keyboard cannot reach.
#[derive(Debug)]
pub(crate) struct InteractiveSupportsFocus {
    /// Tags that are not checked.
    allowed: Vec<String>,
}

impl InteractiveSupportsFocus {
    pub(crate) fn new(options: &Options) -> Result<Self, String> {
        const OPTION: &str = "allowList";
        known_options(options, &[OPTION])?;
        let allowed = if options.contains_key(OPTION) {
            names(options, OPTION)?
        } else {
            vec!["form".to_owned()]
        };
        Ok(Self { allowed })
    }
}

impl Rule for InteractiveSupportsFocus {
    fn check_template(&self, context: &mut Context<'_, '_>) {
        let template = context.template;
        let hidden = elements::hidden_from_screen_reader(context);
        for (id, element) in elements::elements(template) {
            let is_interaction = |output: &String| {
                output == "click"
                    || ["keyup", "keydown", "keypress"]
                        .iter()
                        .any(|event| output.starts_with(event))
            };
            if !elements::is_dom(element, context)
                || !elements::outputs(element, context).iter().any(is_interaction)
                || self.allowed.iter().any(|tag| tag.eq_ignore_ascii_case(element.key))
                || elements::is_disabled(element, context)
                || elements::is_marked(&hidden, id)
                || elements::has_presentation_role(element, context)
            {
                continue;
            }
            let has_tabindex = elements::bindings(element, context)
                .iter()
                .any(|binding| binding.name == "tabindex");
            if !has_tabindex
                && !elements::is_interactive(element, context)
                && !elements::has_non_interactive_role(element, context)
                && !elements::is_content_editable(element, context)
            {
                context.report(
                    element.start_tag,
                    "Elements with interaction handlers must be focusable.",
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
            &only("interactive-supports-focus", ""),
            &[
                "<div></div>",
                r#"
      <div aria-hidden (click)="onClick()"></div>
      <div aria-hidden="true" (click)="onClick()"></div>
      <div [attr.aria-hidden]="true" (click)="onClick()"></div>
    "#,
                r#"
      <div role="button" aria-disabled="true" (click)="onClick()"></div>
      <div role="button" [attr.aria-disabled]="true" (click)="onClick()"></div>
    "#,
                r#"
      <div role="presentation" (click)="onClick()"></div>
      <div role="none" (click)="onClick()"></div>
    "#,
                r#"
      <div role="progressbar" (click)="onClick()"></div>
      <div role="region" (click)="onClick()"></div>
    "#,
                r#"
      <input type="hidden" (click)="onClick()">
      <input type="hidden" (click)="onClick()" tabindex="-1">
      <input type="hidden" (click)="onClick()" [attr.tabindex]="-1">
    "#,
                r#"
      <input type="text" (keyup)="onKeyUp()">
      <input (keydown)="onKeydown()">
      <input (click)="onClick()" role="combobox">
      <button (click)="onClick()" class="foo">Foo</button>
      <option (click)="onClick()" class="foo">Food</option>
      <select (click)="onClick()" class="foo"></select>
      <summary (click)="onClick()">Foo</summary>
      <textarea (keypress)="onKeypress()" class="foo"></textarea>
    "#,
                r#"
      <input disabled type="text" (click)="onClick()">
      <button disabled (click)="onClick()" class="foo">Foo</button>
      <select disabled (click)="onClick()" class="foo"></select>
    "#,
                r##"
      <area href="#" (click)="onClick()" class="foo"/>
      <area (click)="onClick()" tabindex=0 class="foo"/>
    "##,
                r#"
      <a (click)="onClick()" tabindex="0">Click me</a>
      <a (click)="onClick()" tabindex={{0}}>Click me</a>
      <a (click)="onClick()" [attr.tabindex]="0">Click me</a>
      <a (click)="onClick()" tabindex="bad">Click me</a>
      <a (click)="onClick()" [attr.tabindex]="undefined"}>Click me</a>
      <a (click)="onClick()" [attr.tabindex]="dynamicTabindex">Click me</a>
    "#,
                r##"<a role="button" (click)="onClick()" href="#">hash</a>"##,
                r#"
      <a (click)="onClick()" href="http://x.y.z">x.y.z</a>
      <a role="link" (click)="onClick()" href="http://x.y.z">x.y.z</a>
      <a (click)="onClick()" href="javascript:void(0);">Click ALL the things!</a>
    "#,
                r#"
      <a routerLink="route" (click)="onClick()"></a>
      <a [routerLink]="route" (click)="onClick()"></a>
    "#,
                r#"
      <div (click)="onClick()" tabindex="invalid"></div>
      <div (click)="onClick()" [attr.tabindex]="undefined"></div>
      <span (click)="onClick()" [attr.tabindex]=="false">Submit</span>
      <span (click)="onClick()" [attr.tabindex]=="null">Submit</span>
    "#,
                r#"
      <span (click)="onClick()" tabindex="0">Click me!</span>
      <span (click)="onClick()" [attr.tabindex]="0">Click me!</span>
      <span (click)="onClick()" tabindex="-1">Click me!</span>
      <span (click)="onClick()" [attr.tabindex]="-1">Click me!</span>
    "#,
                r#"
      <div role="button" tabindex="0" (click)="onClick()"></div>
      <div role="checkbox" tabindex="0" (click)="onClick()"></div>
      <div role="link" tabindex="0" (click)="onClick()"></div>
      <div role="menuitem" tabindex="0" (click)="onClick()"></div>
      <div role="checkbox" tabindex="0" (click)="onClick()"></div>
      <div role="menuitem" tabindex="0" (click)="onClick()"></div>
      <div role="option" tabindex="0" (click)="onClick()"></div>
      <div role="radio" tabindex="0" (click)="onClick()"></div>
      <div role="spinbutton" tabindex="0" (click)="onClick()"></div>
      <div role="switch" tabindex="0" (click)="onClick()"></div>
      <div role="tablist" tabindex="0" (click)="onClick()"></div>
      <div role="tab" tabindex="0" (click)="onClick()"></div>
      <div role="textbox" tabindex="0" (click)="onClick()"></div>
    "#,
                r#"
      <div contenteditable="true" (keyup)="onKeyUp()">Edit this text</div>
      <div [attr.contenteditable]="true" (keydown)="onKeyDown()">Edit this text</div>
      <div contenteditable (keypress)="onKeyPress()">Edit this too!</div>
    "#,
                r#"<test-component (keydown)="onKeyDown()"></test-component>"#,
                r#"<form (keydown)="onKeyDown()"></form>"#,
            ],
        );
    }

    #[test]
    fn accepts_2() {
        assert_valid(
            &only("interactive-supports-focus", r#", {"allowList":["form","section"]}"#),
            &[r#"
      <form (keydown)="onKeyDown()"></form>
      <section (keydown)="onKeyDown()"></section>
    "#],
        );
    }

    #[test]
    fn reports_1() {
        insta::assert_snapshot!(invalid(
            &only("interactive-supports-focus", ""),
            &[
                r#"
      <div aria-hidden="false" (click)="onClick()"></div>
    "#,
                r#"
      <div [attr.aria-hidden]="false" (click)="onClick()"></div>
    "#,
                r#"
      <div role="button" aria-disabled="false" (click)="onClick()"></div>
    "#,
                r#"
      <div [attr.aria-disabled]="false" (click)="onClick()"></div>
    "#,
                r#"
      <div role="button" (click)="onClick()"></div>
    "#,
                r#"
      <span (click)="onClick()">Submit</span>
    "#,
                r#"
      <SPAN (click)="onClick()">Submit</SPAN>
    "#,
                r#"
      <div (click)="onClick()" [attr.aria-label]="clickableThing"></div>
    "#,
                r#"
      <div (click)="onClick()" role="invalid"></div>
    "#,
                r#"
      <area (click)="onClick()" class="foo">
    "#,
                r#"
      <a (click)="onClick()">Click me</a>
    "#,
                r#"
      <div (keyup)="onKeyUp()" (keydown)="onKeyDown()" (keypress)="onKeyPress()">Cannot be focused</div>
    "#,
                r#"
      <div [attr.contenteditable]="false" (keyup)="onKeyUp()">Cannot be focused</div>
    "#,
            ],
        ));
    }

    #[test]
    fn reports_2() {
        insta::assert_snapshot!(invalid(
            &only("interactive-supports-focus", r#", {"allowList":[]}"#),
            &[r#"
      <form (keydown)="onKeyDown()"></form>
    "#,],
        ));
    }
}
