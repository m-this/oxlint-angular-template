use oxlint_angular_template_syntax::ast::Element;

use super::{
    Options,
    directive_names::DirectiveNames,
    elements::{self, Value},
    flag, known_options, names,
};
use crate::{Context, Rule};

const KEY_EVENTS: [&str; 3] = ["keyup", "keydown", "keypress"];
const HELP: &str = "Handle the keyboard too, or use a `<button>`";

/// A `(click)` that only a pointer can trigger.
#[derive(Debug)]
pub(crate) struct ClickEventsHaveKeyEvents {
    /// Attributes and inputs that excuse an element.
    ignored_directives: DirectiveNames,
    require_key_code: bool,
    /// Lowercased.
    allowed_key_codes: Vec<String>,
}

impl ClickEventsHaveKeyEvents {
    pub(crate) fn new(options: &Options) -> Result<Self, String> {
        const IGNORED: &str = "ignoreWithDirectives";
        const REQUIRE: &str = "requireKeyCode";
        const ALLOWED: &str = "allowedKeyCodes";
        known_options(options, &[IGNORED, REQUIRE, ALLOWED])?;
        let allowed_key_codes = names(options, ALLOWED)?;
        Ok(Self {
            ignored_directives: DirectiveNames::new(options, IGNORED)?,
            require_key_code: flag(options, REQUIRE, false)?,
            allowed_key_codes: allowed_key_codes.iter().map(|code| code.to_lowercase()).collect(),
        })
    }

    fn is_excused<'a>(&self, element: &Element<'a>, context: &Context<'_, 'a>) -> bool {
        let bindings = elements::bindings(element, context);
        bindings.iter().any(|binding| self.ignored_directives.matches(binding.name))
            || elements::has_presentation_role(element, context)
            || elements::is_interactive(element, context)
            || elements::value_of(&bindings, "role", context) == Some(Value::Text("button"))
    }

    /// What is missing for a click whose element handles these key events.
    fn problem(&self, key_events: &[&String]) -> Option<String> {
        const EVENTS: &str = "keyup, keydown or keypress event";
        let key_code = |event: &&String| {
            let (_, code) = event.rsplit_once('.')?;
            (!code.is_empty()).then(|| code.to_lowercase())
        };
        let needs_key_code = self.require_key_code || !self.allowed_key_codes.is_empty();
        let is_satisfying = |event: &&String| match key_code(event) {
            _ if !needs_key_code => true,
            Some(code) => {
                self.allowed_key_codes.is_empty() || self.allowed_key_codes.contains(&code)
            }
            None => false,
        };
        if key_events.iter().any(is_satisfying) {
            None
        } else if key_events.is_empty() {
            Some(format!("click must be accompanied by either {EVENTS} for accessibility."))
        } else if self.allowed_key_codes.is_empty() {
            Some(format!(
                "click must be accompanied by a {EVENTS} that specifies a key (e.g. `(keydown.enter)`) for accessibility."
            ))
        } else {
            let allowed = self.allowed_key_codes.join(", ");
            Some(format!(
                "click must be accompanied by a {EVENTS} for one of the allowed keys ({allowed}) for accessibility."
            ))
        }
    }
}

impl Rule for ClickEventsHaveKeyEvents {
    fn check_template(&self, context: &mut Context<'_, '_>) {
        let template = context.template;
        let hidden = elements::hidden_from_screen_reader(context);
        for (id, element) in elements::elements(template) {
            if !elements::is_dom(element, context) {
                continue;
            }
            let outputs = elements::outputs(element, context);
            if !outputs.iter().any(|output| output == "click")
                || elements::is_marked(&hidden, id)
                || self.is_excused(element, context)
            {
                continue;
            }
            let is_key_event = |output: &&String| {
                let event = output.split_once('.').map_or(output.as_str(), |(event, _)| event);
                KEY_EVENTS.contains(&event)
            };
            let key_events = outputs.iter().filter(is_key_event).collect::<Vec<_>>();
            if let Some(message) = self.problem(&key_events) {
                context.report(element.start_tag, message, HELP);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    // The valid and invalid cases of angular-eslint 22.9.0
    use crate::{
        Config,
        rules::tests::{assert_valid, invalid, only},
    };

    #[test]
    fn ignores_directives_by_regular_expression() {
        let config =
            only("click-events-have-key-events", r#", {"ignoreWithDirectives":["/^TUI/i"]}"#);
        assert_valid(
            &config,
            &[
                r#"<div tuiLink (click)="onClick()"></div>"#,
                r#"<div [tuiOption]="option" (click)="onClick()"></div>"#,
            ],
        );
        invalid(&config, &[r#"<div myTui (click)="onClick()"></div>"#]);
        let refused =
            only("click-events-have-key-events", r#", {"ignoreWithDirectives":["/(?=x)/"]}"#);
        assert!(Config::from_json(&refused).is_err());
    }

    #[test]
    fn accepts_1() {
        assert_valid(
            &only("click-events-have-key-events", ""),
            &[
                r#"
        <div (click)="onClick()" (keyup)="onKeyup()"></div>
        <div (keyup)="onKeyup()" (click)="onClick()"></div>
        <div (click)="onClick()" (keyup)="onKeyup()" (handleSomething)="handleSomething()"></div>
      "#,
                r#"<div (click)="onClick()" (keyup.enter)="onKeyup()"></div>"#,
                r#"<cui-button (click)="onClick()"></cui-button>"#,
                r#"
        <div (click)="onClick()" aria-hidden></div>
        <div (click)="onClick()" aria-hidden="true"></div>
        <div (click)="onClick()" [attr.aria-hidden]="true"></div>
      "#,
                r#"
        <div (click)="onClick()" role="presentation"></div>
        <div (click)="onClick()" [attr.role]="'none'"></div>
      "#,
                r##"
        <input (click)="onClick()">
        <button (click)="onClick()"></button>
        <textarea (click)="onClick()"></textarea>
        <select (click)="onClick()">
          <option (click)="onClick()"></option>
        </select>
        <textarea (click)="onClick()"></textarea>
        <a href="#" (click)="onClick()"></a>
        <a [attr.href]="href" class="anchor" (click)="onClick()"></a>
        <a [routerLink]="'route'" (click)="onClick()"></a>
        <div role="button" (click)="doSomething()"></div>
        <span role="button" (click)="doSomething()"></span>
        <p role="button" (click)="doSomething()"></p>
      "##,
            ],
        );
    }

    #[test]
    fn accepts_2() {
        assert_valid(
            &only("click-events-have-key-events", r#", {"ignoreWithDirectives":["myDirective"]}"#),
            &[
                r#"<div myDirective (click)="onClick()"></div>"#,
                r#"<div [myDirective] (click)="onClick()"></div>"#,
            ],
        );
    }

    #[test]
    fn accepts_4() {
        assert_valid(
            &only("click-events-have-key-events", r#", {"requireKeyCode":true}"#),
            &[r#"
        <div (click)="onClick()" (keydown.enter)="onKeydown()"></div>
        <div (click)="onClick()" (keyup.shift.space)="onKeyup()"></div>
        <div (click)="onClick()" (keydown)="onKeydown()" (keydown.enter)="onKeydown()"></div>
      "#],
        );
    }

    #[test]
    fn accepts_5() {
        assert_valid(
            &only("click-events-have-key-events", r#", {"allowedKeyCodes":["Enter","ArrowLeft"]}"#),
            &[r#"
        <div (click)="onClick()" (keydown.enter)="onKeydown()"></div>
        <div (click)="onClick()" (keyup.Enter)="onKeyup()"></div>
        <div (click)="onClick()" (keydown.shift.arrowleft)="onKeydown()"></div>
        <div (click)="onClick()" (keydown.space)="onKeydown()" (keydown.enter)="onKeydown()"></div>
      "#],
        );
    }

    #[test]
    fn reports_1() {
        insta::assert_snapshot!(invalid(
            &only("click-events-have-key-events", ""),
            &[
                r#"
        <div (click)="onClick()"></div>
      "#,
                r#"
      <div (click)="onClick()" (handleSomething)="handleSomething()"></div>
    "#,
                r#"
        <header (click)="onClick()"></header>
      "#,
                r#"
        <a (click)="onClick()"></a>
      "#,
                r#"
        <A (click)="onClick()"></A>
      "#,
                r#"
        <div (click)="onClick()" aria-hidden="false"></div>
      "#,
                r#"
        <div (click)="onClick()" [attr.aria-hidden]="'false'"></div>
      "#,
                r#"
        <div (click)="onClick()" role="header"></div>
      "#,
                r#"
        <div (click)="onClick()" role="aside"></div>
      "#,
                r#"
        <div (click)="onClick()" [attr.role]="'header'"></div>
      "#,
                r#"
      <div (click)="onClick()" [attr.aria-hidden]="ariaHidden"></div>
    "#,
                r#"
      <div (click)="onClick()" [attr.hidden]="hidden"></div>
    "#,
            ],
        ));
    }

    #[test]
    fn reports_2() {
        insta::assert_snapshot!(invalid(
            &only(
                "click-events-have-key-events",
                r#", {"ignoreWithDirectives":["testDirective","otherDirective"]}"#
            ),
            &[r#"
      <div myDirective (click)="onClick()"></div>
    "#,],
        ));
    }

    #[test]
    fn reports_4() {
        insta::assert_snapshot!(invalid(
            &only("click-events-have-key-events", r#", {"requireKeyCode":true}"#),
            &[
                r#"
      <div (click)="onClick()" (keydown)="onKeydown()"></div>
    "#,
                r#"
      <div (click)="onClick()"></div>
    "#,
            ],
        ));
    }

    #[test]
    fn reports_5() {
        insta::assert_snapshot!(invalid(
            &only(
                "click-events-have-key-events",
                r#", {"allowedKeyCodes":["Enter","ArrowLeft","ArrowRight"]}"#
            ),
            &[r#"
      <div (click)="onClick()" (keydown.space)="onKeydown()"></div>
    "#,],
        ));
    }

    #[test]
    fn reports_6() {
        insta::assert_snapshot!(invalid(
            &only("click-events-have-key-events", r#", {"allowedKeyCodes":["Enter"]}"#),
            &[r#"
      <div (click)="onClick()" (keydown)="onKeydown()"></div>
    "#,],
        ));
    }
}
