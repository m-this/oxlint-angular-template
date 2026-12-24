use oxlint_angular_template_syntax::Span;
use regex::Regex;
use serde_json::Value;

use super::super::{Options, directive_names::compile, flag, known_options, names};
use crate::{Fix, Remedy, Rule, TypeScriptContext};

#[derive(Debug)]
pub(crate) struct SpacedComment {
    wants_space: bool,
    line: Style,
    block: Style,
    /// Whether the end of a block follows the same rule as its start.
    is_balanced: bool,
}

/// What comments of a kind may start and end with.
#[derive(Debug)]
struct Style {
    markers: Vec<String>,
    has_exceptions: bool,
    start: Regex,
    end: Regex,
    marker: Regex,
}

impl SpacedComment {
    pub(crate) fn new(options: &[Value]) -> Result<Self, String> {
        let nothing = Options::new();
        let (when, named) = match options {
            [] => ("always", &nothing),
            [Value::String(when)] => (when.as_str(), &nothing),
            [Value::String(when), Value::Object(named)] => (when.as_str(), named),
            _ => return Err("takes \"always\" or \"never\", then an object".to_owned()),
        };
        let wants_space = match when {
            "always" => true,
            "never" => false,
            _ => return Err("the first option must be \"always\" or \"never\"".to_owned()),
        };
        known_options(named, &["exceptions", "markers", "line", "block"])?;
        let of_kind = |kind: &str| match named.get(kind) {
            None => Ok(&nothing),
            Some(Value::Object(options)) => Ok(options),
            Some(_) => Err(format!("\"{kind}\" must be an object")),
        };
        let (line, block) = (of_kind("line")?, of_kind("block")?);
        known_options(line, &["exceptions", "markers"])?;
        known_options(block, &["exceptions", "markers", "balanced"])?;
        Ok(Self {
            wants_space,
            line: Style::new(wants_space, line, named)?,
            block: Style::new(wants_space, block, named)?,
            is_balanced: flag(block, "balanced", false)?,
        })
    }
}

impl Style {
    fn new(wants_space: bool, own: &Options, shared: &Options) -> Result<Self, String> {
        let list = |option| names(if own.contains_key(option) { own } else { shared }, option);
        let exceptions = list("exceptions")?;
        let mut markers = list("markers")?;
        // For JSDoc
        if markers.iter().all(|marker| marker != "*") {
            markers.push("*".to_owned());
        }
        let escaped = markers.iter().map(|it| regex::escape(it)).collect::<Vec<_>>().join("|");
        let repeated = exceptions.iter().map(|it| format!("(?:{})+", regex::escape(it)));
        let repeated = repeated.collect::<Vec<_>>().join("|");
        let space = if exceptions.is_empty() {
            r"\s".to_owned()
        } else {
            format!(r"(?:\s|(?:{repeated})(?:$|[\n\r\x{{2028}}\x{{2029}}]))")
        };
        let (start, end) = if wants_space {
            (format!("^(?:{escaped})?{space}"), format!("{space}$"))
        } else {
            (format!(r"^({escaped})?[ \t]+"), r"[ \t]+$".to_owned())
        };
        Ok(Self {
            has_exceptions: !exceptions.is_empty(),
            start: compile(&start, "")?,
            end: compile(&end, "")?,
            marker: compile(&format!("^(?:{escaped})"), "")?,
            markers,
        })
    }
}

impl Rule for SpacedComment {
    fn check_typescript(&self, context: &mut TypeScriptContext<'_>) {
        for comment in context.comments() {
            let is_block = context.text(comment.span).starts_with("/*");
            let style = if is_block { &self.block } else { &self.line };
            let text = context.text(comment.content);
            if text.is_empty() || style.markers.iter().any(|marker| marker == text) {
                continue;
            }
            let opening = if is_block { "/*" } else { "//" };
            let start = self.check_start(text, opening, style);
            let end = if is_block && self.is_balanced { self.check_end(text, style) } else { None };
            for (message, range, replacement) in start.into_iter().chain(end) {
                let at = |bytes| comment.content.start + u32::try_from(bytes).unwrap_or(u32::MAX);
                let fix = Fix::replace(Span::new(at(range.start), at(range.end)), replacement);
                context.report_with(comment.span, message, Some(Remedy::Fix(fix)));
            }
        }
    }
}

/// A message, what to replace in the text of the comment, and by what.
type Problem = (String, std::ops::Range<usize>, &'static str);

impl SpacedComment {
    fn check_start(&self, text: &str, opening: &str, style: &Style) -> Option<Problem> {
        let start = style.start.captures(text);
        if self.wants_space {
            if start.is_some() {
                return None;
            }
            let marker = style.marker.find(text).map_or("", |marker| marker.as_str());
            let exception = if style.has_exceptions { "exception block, " } else { "" };
            let message =
                format!("Expected {exception}space or tab after '{opening}{marker}' in comment.");
            return Some((message, marker.len()..marker.len(), " "));
        }
        let start = start?;
        let end = start.get(0)?.end();
        Some(match start.get(1) {
            Some(marker) => {
                let written = marker.as_str();
                let message =
                    format!("Unexpected space or tab after marker ({written}) in comment.");
                (message, marker.end()..end, "")
            }
            None => (format!("Unexpected space or tab after '{opening}' in comment."), 0..end, ""),
        })
    }

    fn check_end(&self, text: &str, style: &Style) -> Option<Problem> {
        let end = style.end.find(text);
        if !self.wants_space {
            let message = "Unexpected space or tab before '*/' in comment.".to_owned();
            return end.map(|end| (message, end.range(), ""));
        }
        let message = "Expected space or tab before '*/' in comment.".to_owned();
        end.is_none().then_some((message, text.len()..text.len(), " "))
    }
}
