//! `oxlint-angular-template`: lints Angular templates, next to oxlint.

mod arguments;
mod error;
mod files;
mod lsp;
mod report;
mod run;

use std::{
    io::{self, Write},
    process::ExitCode,
};

use arguments::{Arguments, Command};
use error::CliError;

const HELP: &str = "\
Lints Angular templates, in .html files and inline in components, and TypeScript code.

Usage: oxlint-angular-template [OPTIONS] [PATH]...
       oxlint-angular-template --lsp [OPTIONS]

Arguments:
  [PATH]...              Files or directories to lint [default: .]

Options:
  -c, --config <FILE>    Configuration [default: oxlint-angular-template.json, when it exists]
  -f, --format <FORMAT>  default, json or unix
      --fix              Make the fixes that keep the meaning of the code
      --fix-suggestions  Make the changes suggested for diagnostics that have only one
      --deny-warnings    Fail when there are warnings
      --max-warnings <N> Fail when there are more warnings
      --report-unused-disable-directives
                         Warn about the comments that disable nothing
      --report-unused-disable-directives-severity <SEVERITY>
                         The same as off, warn or error
      --threads <N>      Number of threads [default: one per core]
      --lsp              Start a language server on stdin and stdout, for editors. Takes --config
                         and the options about unused directives
  -h, --help             Print this help
  -V, --version          Print the version

Exit status: 0 without errors, 1 with errors in the code or too many warnings, 2 when the run
failed.
";

fn main() -> ExitCode {
    match execute() {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::from(1),
        Err(error) => {
            // Nothing is left to do when even stderr is closed
            let _ = writeln!(io::stderr(), "oxlint-angular-template: {error}");
            ExitCode::from(2)
        }
    }
}

/// Whether the templates pass.
fn execute() -> Result<bool, CliError> {
    match arguments::parse(lexopt::Parser::from_env())? {
        Command::Help => io::stdout().write_all(HELP.as_bytes())?,
        Command::Version => writeln!(io::stdout(), "{}", env!("CARGO_PKG_VERSION"))?,
        Command::Lint(arguments) => return lint(&arguments),
        Command::Serve(arguments) => lsp::serve(&arguments)?,
    }
    Ok(true)
}

fn lint(arguments: &Arguments) -> Result<bool, CliError> {
    let outcome = run::run(arguments)?;
    let output = report::render(&outcome, arguments.format)?;
    let mut stdout = io::stdout().lock();
    stdout.write_all(output.as_bytes())?;
    stdout.flush()?;
    Ok(!outcome.is_failure())
}
