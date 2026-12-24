use std::{num::NonZeroUsize, path::PathBuf};

use lexopt::{Arg, ValueExt};
use oxlint_angular_template_linter::FixKinds;

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Command {
    Help,
    Version,
    Lint(Arguments),
}

#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct Arguments {
    /// The current directory when empty.
    pub(crate) paths: Vec<PathBuf>,
    pub(crate) config: Option<PathBuf>,
    pub(crate) format: Format,
    pub(crate) threads: Option<NonZeroUsize>,
    pub(crate) fix: FixKinds,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Format {
    #[default]
    Graphical,
    Json,
    Unix,
}

pub(crate) fn parse(mut parser: lexopt::Parser) -> Result<Command, lexopt::Error> {
    let mut arguments = Arguments::default();
    while let Some(argument) = parser.next()? {
        match argument {
            Arg::Short('h') | Arg::Long("help") => return Ok(Command::Help),
            Arg::Short('V') | Arg::Long("version") => return Ok(Command::Version),
            Arg::Short('c') | Arg::Long("config") => {
                arguments.config = Some(parser.value()?.into());
            }
            Arg::Short('f') | Arg::Long("format") => {
                arguments.format = parser.value()?.parse_with(format)?;
            }
            Arg::Long("threads") => arguments.threads = Some(parser.value()?.parse()?),
            Arg::Long("fix") => arguments.fix.fixes = true,
            Arg::Long("fix-suggestions") => arguments.fix.suggestions = true,
            Arg::Value(path) => arguments.paths.push(path.into()),
            argument => return Err(argument.unexpected()),
        }
    }
    Ok(Command::Lint(arguments))
}

fn format(name: &str) -> Result<Format, &'static str> {
    match name {
        "default" => Ok(Format::Graphical),
        "json" => Ok(Format::Json),
        "unix" => Ok(Format::Unix),
        _ => Err("expected default, json or unix"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse_all(arguments: &[&str]) -> Result<Command, lexopt::Error> {
        parse(lexopt::Parser::from_args(arguments))
    }

    #[test]
    fn reads_options_and_paths() {
        let expected = Arguments {
            paths: vec!["src".into(), "a.html".into()],
            config: Some("lint.json".into()),
            format: Format::Json,
            threads: NonZeroUsize::new(2),
            fix: FixKinds { fixes: true, suggestions: true },
        };
        let arguments = [
            "--fix",
            "--fix-suggestions",
            "src",
            "-f",
            "json",
            "--config=lint.json",
            "--threads",
            "2",
            "a.html",
        ];
        assert_eq!(parse_all(&arguments).unwrap(), Command::Lint(expected));
    }

    #[test]
    fn rejects_what_it_does_not_know() {
        for arguments in
            [&["--fix-dangerously"][..], &["-f", "xml"], &["--threads", "0"], &["--config"]]
        {
            assert!(parse_all(arguments).is_err(), "{arguments:?}");
        }
    }
}
