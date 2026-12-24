use oxlint_angular_template_syntax::{
    Span,
    ast::{Element, Namespace},
};

use super::bindings::is_dom_element;
use crate::{Context, Rule};

/// `<app-card></app-card>` for `<app-card />`.
#[derive(Debug)]
pub(crate) struct PreferSelfClosingTags;

impl Rule for PreferSelfClosingTags {
    fn check_element<'a>(&self, element: &Element<'a>, context: &mut Context<'_, 'a>) {
        // Browsers read `index.html` as it is, and do not know `<app-root />`
        if context.file_name == Some("index.html")
            || element.namespace != Namespace::Html
            || is_dom_element(element)
        {
            return;
        }
        let Some(end_tag) = element.end_tag else { return };
        let inside = Span::new(element.start_tag.end, end_tag.span.start);
        if context.text(inside).trim().is_empty() {
            context.report(
                end_tag.span,
                "Use self-closing tags for elements with a closing tag but no content.",
                "End the start tag with `/>`, and remove the end tag",
            );
        }
    }
}

#[cfg(test)]
#[path = "prefer_self_closing_tags_tests.rs"]
mod tests;
