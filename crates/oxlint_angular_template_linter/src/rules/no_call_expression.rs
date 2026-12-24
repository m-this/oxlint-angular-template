use oxc_ast::ast::CallExpression;
use oxc_ast_visit::{Visit, walk};
use oxlint_angular_template_syntax::Code;

use super::{
    Options,
    bindings::{is_in_any, output_values},
    expressions::callee_name,
    known_options, names, text,
};
use crate::{Context, Rule};

/// `{{ total() }}`, computed again by each change detection.
#[derive(Debug)]
pub(crate) struct NoCallExpression {
    names: Vec<String>,
    prefix: Option<String>,
    suffix: Option<String>,
}

impl NoCallExpression {
    pub(crate) fn new(options: &Options) -> Result<Self, String> {
        known_options(options, &["allowList", "allowPrefix", "allowSuffix"])?;
        Ok(Self {
            names: names(options, "allowList")?,
            prefix: text(options, "allowPrefix")?,
            suffix: text(options, "allowSuffix")?,
        })
    }

    fn allows(&self, name: &str) -> bool {
        let is_affix = |affix: &Option<String>, matches: fn(&str, &str) -> bool| {
            affix.as_deref().is_some_and(|affix| !affix.is_empty() && matches(name, affix))
        };
        name == "$any"
            || self.names.iter().any(|allowed| allowed == name)
            || is_affix(&self.prefix, |name, prefix| name.starts_with(prefix))
            || is_affix(&self.suffix, |name, suffix| name.ends_with(suffix))
    }
}

impl Rule for NoCallExpression {
    fn check_template(&self, context: &mut Context<'_, '_>) {
        let outputs = output_values(context);
        for code in &context.template.codes {
            if !is_in_any(&outputs, code.span) {
                Visitor { rule: self, code, context }.visit_expression(code.expression());
            }
        }
    }
}

struct Visitor<'v, 't, 'a> {
    rule: &'v NoCallExpression,
    code: &'v Code<'a>,
    context: &'v mut Context<'t, 'a>,
}

impl<'a> Visit<'a> for Visitor<'_, '_, 'a> {
    fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
        // Angular has another node for `a?.()`, which angular-eslint does not look at
        if !call.optional && !callee_name(&call.callee).is_some_and(|name| self.rule.allows(name)) {
            self.context.report(
                self.code.source_span(call.span),
                "Avoid calling expressions in templates",
                "It runs at each change detection: read a property or use a pipe",
            );
        }
        walk::walk_call_expression(self, call);
    }
}

#[cfg(test)]
#[path = "no_call_expression_tests.rs"]
mod tests;
