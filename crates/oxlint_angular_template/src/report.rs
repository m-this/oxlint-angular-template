//! Reports in the formats of oxlint, rendered by its own handlers.

use std::{fmt::Write, sync::Arc};

use oxc_diagnostics::{
    Error, GraphicalReportHandler, JSONReportHandler, NamedSource, OxcDiagnostic, reporter::Info,
};
use oxc_span::Span;
use oxlint_angular_template_linter::{Diagnostic, Severity};

use crate::{
    arguments::Format,
    error::CliError,
    run::{FileReport, Outcome},
};

pub(crate) const PLUGIN: &str = "angular-template";

pub(crate) fn render(outcome: &Outcome, format: Format) -> Result<String, CliError> {
    match format {
        Format::Graphical => graphical(outcome),
        Format::Json => json(outcome),
        Format::Unix => unix(outcome),
    }
}

fn graphical(outcome: &Outcome) -> Result<String, CliError> {
    let handler = GraphicalReportHandler::new();
    let mut output = String::new();
    for error in outcome.reports.iter().flat_map(errors) {
        handler.render_report(&mut output, error.as_ref())?;
        output.push('\n');
    }
    let warnings = outcome.warnings_count();
    let errors = outcome.errors_count();
    writeln!(output, "Found {} and {}.", count(warnings, "warning"), count(errors, "error"))?;
    if outcome.exceeds_warnings() {
        writeln!(output, "Exceeded maximum number of warnings. Found {warnings}.")?;
    }
    writeln!(
        output,
        "Finished in {}ms on {} with {} using {}.",
        outcome.duration.as_millis(),
        count(outcome.files_count, "file"),
        count(outcome.rules_count, "rule"),
        count(outcome.threads_count, "thread"),
    )?;
    Ok(output)
}

/// The object `oxlint --format json` prints.
fn json(outcome: &Outcome) -> Result<String, CliError> {
    let handler = JSONReportHandler::new();
    let mut diagnostics = String::new();
    for (index, error) in outcome.reports.iter().flat_map(errors).enumerate() {
        diagnostics.push_str(if index == 0 { "\n" } else { ",\n" });
        handler.render_report(&mut diagnostics, error.as_ref())?;
    }
    Ok(format!(
        r#"{{ "diagnostics": [{diagnostics}],
"number_of_files": {},
"number_of_rules": {},
"threads_count": {},
"start_time": {} }}
"#,
        outcome.files_count,
        outcome.rules_count,
        outcome.threads_count,
        outcome.duration.as_secs_f64(),
    ))
}

fn unix(outcome: &Outcome) -> Result<String, CliError> {
    let mut output = String::new();
    for report in &outcome.reports {
        let errors = errors(report).collect::<Vec<_>>();
        for (info, diagnostic) in Info::from_diagnostics(&errors).zip(&report.diagnostics) {
            let Info { start, filename, message, rule_id, .. } = info;
            writeln!(
                output,
                "{filename}:{}:{}: {message} [{:?}/{}]",
                start.line,
                start.column,
                diagnostic.severity,
                rule_id.unwrap_or_default()
            )?;
        }
    }
    let total = outcome.severities().count();
    if total > 0 {
        writeln!(output, "\n{}", count(total, "problem"))?;
    }
    Ok(output)
}

fn errors(report: &FileReport) -> impl Iterator<Item = Error> {
    let source = Arc::new(NamedSource::new(report.name.clone(), report.source.clone()));
    let diagnostics = report.diagnostics.iter();
    diagnostics.map(move |diagnostic| error(diagnostic).with_source_code(Arc::clone(&source)))
}

fn error(diagnostic: &Diagnostic) -> OxcDiagnostic {
    let message = diagnostic.message.clone();
    let error = match diagnostic.severity {
        Severity::Error => OxcDiagnostic::error(message),
        Severity::Warning => OxcDiagnostic::warn(message),
    };
    let span = Span::new(diagnostic.span.start, diagnostic.span.end);
    let error = error.with_error_code(PLUGIN, diagnostic.rule).with_label(span);
    match diagnostic.help {
        Some(help) => error.with_help(help),
        None => error,
    }
}

fn count(number: usize, noun: &str) -> String {
    format!("{number} {noun}{}", if number == 1 { "" } else { "s" })
}
