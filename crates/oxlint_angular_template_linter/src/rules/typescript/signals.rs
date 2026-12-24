//! The rules that ask for signals and `output()`.

use super::{
    super::{
        Options, flag, known_options, names,
        selector::{Language, Selector},
        syntax_tree::{Tree, TreeId},
    },
    classes::{INPUT, OUTPUT},
};
use crate::{Fix, Remedy, Rule, Suggestion, TypeScriptContext};
use oxlint_angular_template_syntax::Span;

#[derive(Debug)]
pub(crate) struct PreferOutputEmitterRef {
    output: Selector,
}

impl PreferOutputEmitterRef {
    pub(crate) fn new() -> Result<Self, String> {
        Ok(Self { output: Selector::parse(OUTPUT, Language::TypeScript)? })
    }
}

impl Rule for PreferOutputEmitterRef {
    fn check_typescript(&self, context: &mut TypeScriptContext<'_>) {
        let tree = context.tree();
        for decorator in tree.select(&self.output) {
            context.report(
                tree.span(decorator),
                "Use `OutputEmitterRef` via `output()` for Component and Directive outputs rather \
                 than the legacy `@Output()` decorator",
            );
        }
    }
}

/// The insertion of `readonly` before the name of a property, unless `[` is between them.
fn add_readonly(tree: &Tree, property: TreeId, key: TreeId) -> Option<Fix> {
    let start = tree.span(key).start;
    (!tree.flag(property, "computed")).then(|| Fix::replace(Span::new(start, start), "readonly "))
}

#[derive(Debug)]
pub(crate) struct PreferOutputReadonly {
    /// The properties of each kind of output, with its name.
    outputs: [(Selector, &'static str); 3],
}

impl PreferOutputReadonly {
    pub(crate) fn new() -> Result<Self, String> {
        let parse = |selector: &str| {
            let selector = format!("PropertyDefinition:not([readonly=true]){selector}");
            Selector::parse(&selector, Language::TypeScript)
        };
        let typed = |name, function| {
            parse(&format!(
                ":matches([typeAnnotation.typeAnnotation.typeName.name={name}], \
                 [value.callee.name={function}])"
            ))
        };
        Ok(Self {
            outputs: [
                (parse(&format!(" > {OUTPUT}"))?, "@Output"),
                (typed("OutputEmitterRef", "output")?, "OutputEmitterRef"),
                (typed("OutputRef", "outputFromObservable")?, "OutputRef"),
            ],
        })
    }
}

impl Rule for PreferOutputReadonly {
    fn check_typescript(&self, context: &mut TypeScriptContext<'_>) {
        let tree = context.tree();
        for (selector, name) in &self.outputs {
            for node in tree.select(selector) {
                let is_property = tree.kind(node) == "PropertyDefinition";
                let property = if is_property { Some(node) } else { tree.parent(node) };
                let Some(property) = property else { continue };
                let Some(key) = tree.child(property, "key") else { continue };
                let remedy = add_readonly(tree, property, key).map(|fix| {
                    let message = "Add `readonly` modifier";
                    Remedy::Suggestions(vec![Suggestion { message, fix }])
                });
                context.report_with(
                    tree.span(key),
                    format!(
                        "Prefer to declare `{name}` as `readonly` since they are not supposed to be \
                         reassigned"
                    ),
                    remedy,
                );
            }
        }
    }
}

const SIGNAL_TYPES: [&str; 5] =
    ["InputSignal", "ModelSignal", "Signal", "WritableSignal", "InputSignalWithTransform"];

const SIGNAL_FUNCTIONS: [&str; 10] = [
    "computed",
    "contentChild",
    "contentChildren",
    "input",
    "linkedSignal",
    "model",
    "signal",
    "toSignal",
    "viewChild",
    "viewChildren",
];

#[derive(Debug)]
pub(crate) struct PreferSignals {
    wants_readonly: bool,
    functions: Vec<String>,
    /// Without it when the configuration allows them.
    inputs: Option<Selector>,
    queries: Option<Selector>,
}

impl PreferSignals {
    pub(crate) fn new(options: &Options) -> Result<Self, String> {
        known_options(
            options,
            &[
                "preferReadonlySignalProperties",
                "preferInputSignals",
                "preferQuerySignals",
                "useTypeChecking",
                "additionalSignalCreationFunctions",
            ],
        )?;
        if flag(options, "useTypeChecking", false)? {
            return Err(
                "\"useTypeChecking\" needs the types of the code, which are not read".to_owned()
            );
        }
        let selector = |option, selector| {
            let is_wanted = flag(options, option, true)?;
            let selector = Selector::parse(selector, Language::TypeScript)?;
            Ok::<_, String>(is_wanted.then_some(selector))
        };
        let mut functions = names(options, "additionalSignalCreationFunctions")?;
        functions.extend(SIGNAL_FUNCTIONS.map(str::to_owned));
        Ok(Self {
            wants_readonly: flag(options, "preferReadonlySignalProperties", true)?,
            functions,
            inputs: selector("preferInputSignals", INPUT)?,
            queries: selector(
                "preferQuerySignals",
                "Decorator[expression.type='CallExpression']\
                 [expression.callee.name=/^(ContentChild|ContentChildren|ViewChild|ViewChildren)$/]",
            )?,
        })
    }

    fn is_signal(&self, tree: &Tree, property: TreeId) -> bool {
        if let Some(annotation) = tree.child(property, "typeAnnotation") {
            let name = tree
                .child(annotation, "typeAnnotation")
                .filter(|it| tree.child(*it, "typeArguments").is_some())
                .and_then(|it| tree.child(it, "typeName"))
                .and_then(|it| tree.identifier(it));
            return name.is_some_and(|name| SIGNAL_TYPES.contains(&name));
        }
        let callee =
            |call| tree.child(call, "callee").filter(|_| tree.kind(call) == "CallExpression");
        let member = |id| {
            let name = tree.identifier(tree.child(id, "property")?);
            tree.child(id, "object").filter(|_| tree.kind(id) == "MemberExpression").zip(Some(name))
        };
        let Some(value) = tree.child(property, "value") else { return false };
        let value = match callee(value).and_then(member) {
            Some((object, Some("asReadonly"))) => object,
            _ => value,
        };
        let Some(function) = callee(value) else { return false };
        let function = match member(function) {
            Some((object, Some("required") | None)) => object,
            Some(_) => return false,
            None => function,
        };
        tree.identifier(function).is_some_and(|name| self.functions.iter().any(|it| it == name))
    }
}

impl Rule for PreferSignals {
    fn check_typescript(&self, context: &mut TypeScriptContext<'_>) {
        let tree = context.tree();
        for property in tree.nodes_of("PropertyDefinition").filter(|_| self.wants_readonly) {
            if !tree.flag(property, "readonly")
                && self.is_signal(tree, property)
                && let Some(key) = tree.child(property, "key")
            {
                context.report_with(
                    tree.span(key),
                    "Properties declared using signals should be marked as `readonly` since they \
                     should not be reassigned"
                        .to_owned(),
                    add_readonly(tree, property, key).map(Remedy::Fix),
                );
            }
        }
        for decorator in self.inputs.iter().flat_map(|selector| tree.select(selector)) {
            context.report(
                tree.span(decorator),
                "Use `InputSignal`s (e.g. via `input()`) for Component input properties rather than \
                 the legacy `@Input()` decorator",
            );
        }
        for decorator in self.queries.iter().flat_map(|selector| tree.select(selector)) {
            let name = tree.decorator_name(decorator).unwrap_or_default();
            let mut function = name.to_owned();
            if let Some(first) = function.get_mut(..1) {
                first.make_ascii_lowercase();
            }
            context.report(
                tree.span(decorator),
                format!("Use the `{function}` function instead of the `{name}` decorator"),
            );
        }
    }
}
