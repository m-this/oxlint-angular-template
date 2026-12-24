use std::{num::NonZeroUsize, path::PathBuf};

use lexopt::{Arg, ValueExt};
use oxlint_angular_template_linter::{FixKinds, Level, Severity};

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Command {
    Help,
    Version,
    Lint(Arguments),
    /// Only with the arguments a language server has a use for.
    Serve(Arguments),
}

#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct Arguments {
    /// The current directory when empty.
    pub(crate) paths: Vec<PathBuf>,
    pub(crate) config: Option<PathBuf>,
    pub(crate) format: Format,
    pub(crate) threads: Option<NonZeroUsize>,
    pub(crate) fix: FixKinds,
    pub(crate) deny_warnings: bool,
    pub(crate) warnings_max: Option<usize>,
    /// The configuration decides without it.
    pub(crate) unused_directives: Option<Level>,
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
    let mut is_server = false;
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
            Arg::Long("lsp") => is_server = true,
            Arg::Long("threads") => arguments.threads = Some(parser.value()?.parse()?),
            Arg::Long("fix") => arguments.fix.fixes = true,
            Arg::Long("fix-suggestions") => arguments.fix.suggestions = true,
            Arg::Long("deny-warnings") => arguments.deny_warnings = true,
            Arg::Long("max-warnings") => {
                arguments.warnings_max = Some(parser.value()?.parse()?);
            }
            Arg::Long("report-unused-disable-directives") => {
                set_unused_directives(&mut arguments, Level(Some(Severity::Warning)))?;
            }
            Arg::Long("report-unused-disable-directives-severity") => {
                let level = parser.value()?.parse_with(|name| {
                    Level::from_name(name).ok_or("expected off, warn or error")
                })?;
                set_unused_directives(&mut arguments, level)?;
            }
            Arg::Value(path) => arguments.paths.push(path.into()),
            argument => return Err(argument.unexpected()),
        }
    }
    if !is_server {
        return Ok(Command::Lint(arguments));
    }
    let taken = Arguments {
        config: arguments.config.clone(),
        unused_directives: arguments.unused_directives,
        ..Arguments::default()
    };
    if arguments != taken {
        return Err("--lsp only takes --config and the options about unused directives".into());
    }
    Ok(Command::Serve(arguments))
}

fn set_unused_directives(arguments: &mut Arguments, level: Level) -> Result<(), lexopt::Error> {
    if arguments.unused_directives.replace(level).is_some() {
        return Err("give --report-unused-disable-directives or its severity once".into());
    }
    Ok(())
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
            deny_warnings: true,
            warnings_max: Some(3),
            unused_directives: Some(Level(Some(Severity::Error))),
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
            "--deny-warnings",
            "--max-warnings=3",
            "--report-unused-disable-directives-severity",
            "error",
        ];
        assert_eq!(parse_all(&arguments).unwrap(), Command::Lint(expected));
    }

    #[test]
    fn serves_with_the_options_about_the_configuration() {
        let expected = Arguments {
            config: Some("lint.json".into()),
            unused_directives: Some(Level(Some(Severity::Warning))),
            ..Arguments::default()
        };
        let arguments = ["--lsp", "-c", "lint.json", "--report-unused-disable-directives"];
        assert_eq!(parse_all(&arguments).unwrap(), Command::Serve(expected));
    }

    #[test]
    fn rejects_what_it_does_not_know() {
        for arguments in [
            &["--fix-dangerously"][..],
            &["-f", "xml"],
            &["--threads", "0"],
            &["--config"],
            &["--max-warnings", "-1"],
            &["--lsp", "src"],
            &["--fix", "--lsp"],
            &["--report-unused-disable-directives-severity", "2"],
            &[
                "--report-unused-disable-directives",
                "--report-unused-disable-directives-severity=error",
            ],
        ] {
            assert!(parse_all(arguments).is_err(), "{arguments:?}");
        }
    }
}
