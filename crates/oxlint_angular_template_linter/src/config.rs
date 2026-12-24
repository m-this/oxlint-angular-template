use serde_json::{Map, Value};
use thiserror::Error;

use crate::{
    Rule, Severity,
    rules::{self, RuleDefinition},
};

/// Prefixes a rule name may be written with, ESLint's first.
const RULE_PREFIXES: [&str; 2] = ["@angular-eslint/template/", "angular-template/"];

#[derive(Debug, Error)]
pub enum ConfigError {
    #[error("the configuration is not valid JSON: {0}")]
    Json(#[from] serde_json::Error),
    #[error("{at} must be {expected}")]
    Shape { at: String, expected: &'static str },
    #[error("unknown key \"{0}\", the only one supported is \"rules\"")]
    UnknownKey(String),
    #[error("unknown rule \"{0}\"")]
    UnknownRule(String),
    #[error("rule \"{rule}\": {problem}")]
    Options { rule: &'static str, problem: String },
}

/// The rules to run and their severity.
#[derive(Debug)]
pub struct Config {
    pub(crate) rules: Vec<ConfiguredRule>,
}

#[derive(Debug)]
pub(crate) struct ConfiguredRule {
    pub(crate) name: &'static str,
    pub(crate) severity: Severity,
    pub(crate) rule: Box<dyn Rule>,
}

impl Config {
    /// The rules of angular-eslint's `templateRecommended` that exist here, as errors.
    ///
    /// # Errors
    /// Never in practice: every rule accepts to have no options.
    pub fn recommended() -> Result<Self, ConfigError> {
        Self::from_rules(&Map::new())
    }

    /// Reads `{"rules": {"eqeqeq": ["error", {…}]}}`. A rule it does not name keeps the severity it
    /// has in [`Config::recommended`].
    ///
    /// # Errors
    /// When the JSON, a rule's name, its severity or its options are not valid.
    pub fn from_json(json: &str) -> Result<Self, ConfigError> {
        let Value::Object(mut root) = serde_json::from_str(json)? else {
            return Err(shape("the configuration", "an object"));
        };
        root.remove("$schema");
        let rules = root.remove("rules").unwrap_or_else(|| Value::Object(Map::new()));
        if let Some(key) = root.keys().next() {
            return Err(ConfigError::UnknownKey(key.clone()));
        }
        let Value::Object(rules) = rules else { return Err(shape("\"rules\"", "an object")) };
        Self::from_rules(&rules)
    }

    #[must_use]
    pub fn rules_count(&self) -> usize {
        self.rules.len()
    }

    fn from_rules(settings: &Map<String, Value>) -> Result<Self, ConfigError> {
        for name in settings.keys() {
            if rules::ALL.iter().all(|definition| definition.name != rule_name(name)) {
                return Err(ConfigError::UnknownRule(name.clone()));
            }
        }
        let mut rules = Vec::new();
        for definition in &rules::ALL {
            let setting = settings.iter().find(|(name, _)| rule_name(name) == definition.name);
            rules.extend(configure(definition, setting.map(|(_, setting)| setting))?);
        }
        Ok(Self { rules })
    }
}

/// The rule as set, or `None` when it is off.
fn configure(
    definition: &RuleDefinition,
    setting: Option<&Value>,
) -> Result<Option<ConfiguredRule>, ConfigError> {
    let (level, options) = match setting {
        None => (None, None),
        Some(Value::Array(items)) => match items.as_slice() {
            [level] => (Some(level), None),
            [level, options] => (Some(level), Some(options)),
            _ => return Err(shape(definition.name, "a severity, or [severity, options]")),
        },
        Some(level) => (Some(level), None),
    };
    let severity = match level {
        None => definition.is_recommended.then_some(Severity::Error),
        Some(level) => severity(definition.name, level)?,
    };
    let no_options = Map::new();
    let options = match options {
        None => &no_options,
        Some(Value::Object(options)) => options,
        Some(_) => return Err(shape(definition.name, "given its options as an object")),
    };
    let rule = (definition.build)(options)
        .map_err(|problem| ConfigError::Options { rule: definition.name, problem })?;
    Ok(severity.map(|severity| ConfiguredRule { name: definition.name, severity, rule }))
}

fn severity(rule: &str, level: &Value) -> Result<Option<Severity>, ConfigError> {
    match (level.as_str(), level.as_u64()) {
        (Some("off" | "allow"), _) | (_, Some(0)) => Ok(None),
        (Some("warn"), _) | (_, Some(1)) => Ok(Some(Severity::Warning)),
        (Some("error" | "deny"), _) | (_, Some(2)) => Ok(Some(Severity::Error)),
        _ => Err(shape(rule, "set to \"off\", \"warn\" or \"error\"")),
    }
}

/// A rule's name without its plugin.
pub(crate) fn rule_name(name: &str) -> &str {
    RULE_PREFIXES.iter().find_map(|prefix| name.strip_prefix(prefix)).unwrap_or(name)
}

fn shape(at: &str, expected: &'static str) -> ConfigError {
    ConfigError::Shape { at: at.to_owned(), expected }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn enabled(json: &str) -> Vec<(&'static str, Severity)> {
        let config = Config::from_json(json).unwrap();
        config.rules.iter().map(|rule| (rule.name, rule.severity)).collect()
    }

    #[test]
    fn starts_from_the_recommended_rules() {
        let recommended = ["banana-in-box", "eqeqeq", "no-negated-async", "prefer-control-flow"];
        assert_eq!(enabled("{}"), recommended.map(|name| (name, Severity::Error)));
    }

    #[test]
    fn overrides_severities_by_any_spelling_of_the_name() {
        let json = r#"{ "rules": {
            "@angular-eslint/template/banana-in-box": "off",
            "angular-template/button-has-type": ["warn", { "ignoreWithDirectives": ["x"] }],
            "eqeqeq": 0,
            "no-negated-async": 1
        } }"#;
        let expected = [
            ("button-has-type", Severity::Warning),
            ("no-negated-async", Severity::Warning),
            ("prefer-control-flow", Severity::Error),
        ];
        assert_eq!(enabled(json), expected);
    }

    #[test]
    fn explains_what_is_wrong() {
        let cases = [
            "[]",
            "{",
            r#"{ "plugins": [] }"#,
            r#"{ "rules": [] }"#,
            r#"{ "rules": { "not-a-rule": "error" } }"#,
            r#"{ "rules": { "eqeqeq": "fatal" } }"#,
            r#"{ "rules": { "eqeqeq": ["error", {}, {}] } }"#,
            r#"{ "rules": { "eqeqeq": ["error", { "allowNull": true }] } }"#,
            r#"{ "rules": { "eqeqeq": ["error", { "allowNullOrUndefined": 1 }] } }"#,
            r#"{ "rules": { "banana-in-box": ["error", { "a": 1 }] } }"#,
            r#"{ "rules": { "button-has-type": ["error", { "ignoreWithDirectives": ["/^x/"] }] } }"#,
            r#"{ "rules": { "prefer-static-string-properties": ["error", { "ignore": [1] }] } }"#,
            r#"{ "rules": { "prefer-contextual-for-variables": ["error", { "allowedAliases": [] }] } }"#,
            r#"{ "rules": { "prefer-contextual-for-variables": ["error", { "allowedAliases": { "$i": ["i"] } }] } }"#,
        ];
        let errors =
            cases.map(|json| format!("{json}\n  {}", Config::from_json(json).unwrap_err()));
        insta::assert_snapshot!(errors.join("\n"));
    }
}
