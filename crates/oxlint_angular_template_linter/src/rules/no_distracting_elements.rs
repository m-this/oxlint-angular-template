use super::elements;
use crate::{Context, Rule};

/// `<blink>` and `<marquee>`.
#[derive(Debug)]
pub(crate) struct NoDistractingElements;

impl Rule for NoDistractingElements {
    fn check_template(&self, context: &mut Context<'_, '_>) {
        let template = context.template;
        for (_, element) in elements::elements(template) {
            if matches!(element.key, "blink" | "marquee")
                && let Some(name) = elements::dom_name(element, context)
            {
                let message = format!(
                    "Do not use <{name}> elements as they can create visual accessibility issues and are deprecated"
                );
                context.report(element.start_tag, message, "Show the content without the motion");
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
        assert_valid(&only("no-distracting-elements", ""), &["<div>Valid</div>"]);
    }

    #[test]
    fn reports() {
        insta::assert_snapshot!(invalid(
            &only("no-distracting-elements", ""),
            &[
                "
        <marquee></marquee>{{ test }}
      ",
                "
        <MARQUEE></MARQUEE>{{ test }}
      ",
                "
        <div></div><blink></blink>
      ",
            ],
        ));
    }
}
