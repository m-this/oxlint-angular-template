use regex::{Regex, RegexBuilder};

use super::{Options, names};

/// The entries of an `ignoreWithDirectives` option: names, or regular expressions written as
/// `/^tui/` with the flags of JavaScript after the last slash.
#[derive(Debug)]
pub(crate) struct DirectiveNames(Vec<Entry>);

#[derive(Debug)]
enum Entry {
    Name(String),
    Pattern(Regex),
}

impl DirectiveNames {
    pub(crate) fn new(options: &Options, option: &str) -> Result<Self, String> {
        let entries = names(options, option)?.into_iter().map(|name| {
            let Some((pattern, flags)) = literal(&name) else { return Ok(Entry::Name(name)) };
            compile(pattern, flags)
                .map(Entry::Pattern)
                .map_err(|problem| format!("\"{option}\": {name}: {problem}"))
        });
        entries.collect::<Result<_, _>>().map(Self)
    }

    pub(crate) fn matches(&self, name: &str) -> bool {
        self.0.iter().any(|entry| match entry {
            Entry::Name(entry) => entry == name,
            Entry::Pattern(pattern) => pattern.is_match(name),
        })
    }
}

/// The pattern and the flags of `/pattern/flags`.
fn literal(entry: &str) -> Option<(&str, &str)> {
    let (pattern, flags) = entry.strip_prefix('/')?.rsplit_once('/')?;
    let is_literal = !pattern.is_empty() && flags.bytes().all(|flag| flag.is_ascii_lowercase());
    is_literal.then_some((pattern, flags))
}

/// A regular expression with the flags of JavaScript.
pub(super) fn compile(pattern: &str, flags: &str) -> Result<Regex, String> {
    let mut builder = RegexBuilder::new(pattern);
    for flag in flags.chars() {
        match flag {
            'i' => builder.case_insensitive(true),
            'm' => builder.multi_line(true),
            's' => builder.dot_matches_new_line(true),
            // They do not change whether a name matches.
            'd' | 'g' | 'u' | 'v' => &mut builder,
            _ => return Err(format!("unsupported flag \"{flag}\"")),
        };
    }
    builder.build().map_err(|error| error.to_string())
}
