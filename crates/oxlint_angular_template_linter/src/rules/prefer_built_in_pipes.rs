use oxc_ast::ast::{CallExpression, Expression};
use oxc_ast_visit::{Visit, walk};
use oxc_span::GetSpan;
use oxlint_angular_template_syntax::Code;

use super::{
    Options,
    bindings::{is_in_any, output_values},
    expressions::callee_name,
    flag, known_options, names,
};
use crate::{Context, Rule};

const METHODS: [&str; 4] = ["toLowerCase", "toUpperCase", "toLocaleLowerCase", "toLocaleUpperCase"];

/// `a.toLowerCase()`, which the `lowercase` pipe does once per value.
#[derive(Debug)]
pub(crate) struct PreferBuiltInPipes {
    disallowed_methods: Vec<String>,
    allows_outputs: bool,
}

impl PreferBuiltInPipes {
    pub(crate) fn new(options: &Options) -> Result<Self, String> {
        const METHODS_OPTION: &str = "disallowList";
        const OUTPUTS_OPTION: &str = "allowInOutputHandlers";
        known_options(options, &[METHODS_OPTION, OUTPUTS_OPTION])?;
        let disallowed_methods = if options.contains_key(METHODS_OPTION) {
            names(options, METHODS_OPTION)?
        } else {
            METHODS.map(str::to_owned).to_vec()
        };
        Ok(Self { disallowed_methods, allows_outputs: flag(options, OUTPUTS_OPTION, true)? })
    }
}

impl Rule for PreferBuiltInPipes {
    fn check_template(&self, context: &mut Context<'_, '_>) {
        let allowed = if self.allows_outputs { output_values(context) } else { Vec::new() };
        for code in &context.template.codes {
            if !is_in_any(&allowed, code.span) {
                Visitor { rule: self, code, context }.visit_expression(code.expression());
            }
        }
    }
}

struct Visitor<'v, 't, 'a> {
    rule: &'v PreferBuiltInPipes,
    code: &'v Code<'a>,
    context: &'v mut Context<'t, 'a>,
}

impl<'a> Visit<'a> for Visitor<'_, '_, 'a> {
    fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
        let is_plain_read =
            !matches!(&call.callee, Expression::StaticMemberExpression(member) if member.optional);
        if !call.optional
            && is_plain_read
            && let Some(name) = callee_name(&call.callee)
            && self.rule.disallowed_methods.iter().any(|method| method == name)
        {
            self.context.report(
                self.code.source_span(call.callee.span()),
                format!("Avoid using method \"{name}\" in templates. Prefer the Angular built-in pipes instead (e.g. lowercase, uppercase, titlecase)."),
                "A pipe runs when its value changes, a method at each change detection",
            );
        }
        walk::walk_call_expression(self, call);
    }
}

#[cfg(test)]
#[path = "prefer_built_in_pipes_tests.rs"]
mod tests;
