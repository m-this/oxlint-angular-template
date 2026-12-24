use super::{
    super::{Options, known_options, names},
    classes::readable,
};
use crate::{Rule, TypeScriptContext};

/// `component-class-suffix` and `directive-class-suffix`.
#[derive(Debug)]
pub(crate) struct ClassSuffix {
    decorator: &'static str,
    suffixes: Vec<String>,
}

impl ClassSuffix {
    pub(crate) fn new(decorator: &'static str, options: &Options) -> Result<Self, String> {
        known_options(options, &["suffixes"])?;
        let suffixes = match options.get("suffixes") {
            Some(_) => names(options, "suffixes")?,
            None => vec![decorator.to_owned()],
        };
        Ok(Self { decorator, suffixes })
    }
}

impl Rule for ClassSuffix {
    fn check_typescript(&self, context: &mut TypeScriptContext<'_>) {
        let tree = context.tree();
        for decorator in tree.class_decorators(&[self.decorator]) {
            let mut suffixes = self.suffixes.clone();
            if self.decorator == "Directive" {
                if decorator.property("selector").is_none() {
                    continue;
                }
                if tree.interfaces(decorator.class).any(|name| name.ends_with("Validator")) {
                    suffixes.push("Validator".to_owned());
                }
            }
            let id = tree.child(decorator.class, "id");
            let name = id.and_then(|id| tree.identifier(id));
            if name.is_some_and(|name| suffixes.iter().any(|suffix| name.ends_with(suffix))) {
                continue;
            }
            context.report(
                tree.span(id.unwrap_or(decorator.class)),
                format!(
                    "{} class names should end with one of these suffixes: {}",
                    self.decorator,
                    readable(&suffixes)
                ),
            );
        }
    }
}
