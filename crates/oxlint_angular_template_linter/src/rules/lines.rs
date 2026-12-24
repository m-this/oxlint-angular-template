use oxlint_angular_template_syntax::{Span, Template, ast::NodeKind};

/// The lines of `source` without their breaks, which are those of JavaScript.
pub(super) fn lines(source: &str) -> Vec<Span> {
    let mut lines = Vec::new();
    let mut start = 0;
    for (at, line_break) in source.match_indices(['\n', '\r', '\u{2028}', '\u{2029}']) {
        if line_break == "\n"
            && at == start
            && source.get(..at).is_some_and(|it| it.ends_with('\r'))
        {
            start = at + 1;
            continue;
        }
        lines.push(span(start, at));
        start = at + line_break.len();
    }
    lines.push(span(start, source.len()));
    lines
}

pub(super) fn comments(template: &Template<'_>) -> Vec<Span> {
    let nodes = template.root.nodes.iter();
    let comments = nodes.filter(|node| matches!(&node.kind, NodeKind::Comment(it) if !it.bogus));
    comments.map(|node| node.span).collect()
}

/// Sources are at most [`oxlint_angular_template_syntax::limits::SOURCE_BYTES_MAX`] long, which fits.
fn span(start: usize, end: usize) -> Span {
    let offset = |bytes| u32::try_from(bytes).unwrap_or(u32::MAX);
    Span::new(offset(start), offset(end))
}
