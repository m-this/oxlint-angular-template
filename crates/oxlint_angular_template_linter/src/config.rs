use std::{
    fs::File,
    io::{self, Read},
    path::{Path, PathBuf},
};

use ignore::gitignore::Gitignore;
use oxlint_angular_template_syntax::limits::SOURCE_BYTES_MAX;
use serde_json::{Map, Value};
use thiserror::Error;

use crate::{
    Rule, Severity,
    rules::{self, Build, Plugin, RuleDefinition},
};

mod paths;

/// Prefixes a rule for templates may be written with, ESLint's first.
const RULE_PREFIXES: [&str; 2] = ["@angular-eslint/template/", REPORTED_PREFIX];
/// [`rules::REPORTED_PLUGIN`], as a prefix.
const REPORTED_PREFIX: &str = "angular-template/";
/// How many configurations an `extends` chain may have below the first one.
const EXTENDS_DEPTH_MAX: usize = 16;
/// How many times a configuration may be read through `extends`, since two files may share a base.
const EXTENDS_FILES_MAX: usize = 64;

#[derive(Debug, Error)]
pub enum ConfigError {
    #[error("the configuration is not valid JSON: {0}")]
    Json(#[from] serde_json::Error),
    #[error("the configuration has a \"/\" that starts no comment")]
    StraySlash,
    #[error("{at} must be {expected}")]
    Shape { at: String, expected: &'static str },
    #[error("unknown key \"{0}\"")]
    UnknownKey(String),
    #[error("unknown rule \"{0}\"")]
    UnknownRule(String),
    #[error("rule \"{rule}\": {problem}")]
    Options { rule: &'static str, problem: String },
    #[error("invalid pattern \"{pattern}\": {problem}")]
    Pattern { pattern: String, problem: String },
    #[error("cannot read the file: {0}")]
    Read(#[from] io::Error),
    #[error("cannot extend \"{0}\": named configurations are not supported, give a path")]
    NamedExtends(String),
    #[error("\"extends\" goes back to {path}", path = .0.display())]
    CircularExtends(PathBuf),
    #[error("\"extends\" is nested more than {EXTENDS_DEPTH_MAX} levels deep")]
    ExtendsTooDeep,
    #[error("\"extends\" reads more than {EXTENDS_FILES_MAX} files")]
    ExtendsTooMany,
    #[error("in {path}: {source}", path = path.display())]
    Extended { path: PathBuf, source: Box<ConfigError> },
}

/// The rules to run and their severity, and the files they apply to.
#[derive(Debug)]
pub struct Config {
    /// The directory of the configuration file, which its patterns are relative to.
    root: PathBuf,
    /// One per rule of [`rules::all`], `None` when it is off.
    rules: Vec<Option<ConfiguredRule>>,
    overrides: Vec<Override>,
    ignored: Gitignore,
    pub options: LinterOptions,
}

/// The `options` of oxlint that exist here. The caller applies those about warnings.
#[derive(Clone, Debug, Default)]
pub struct LinterOptions {
    /// Whether a warning is a failure.
    pub deny_warnings: bool,
    /// How many warnings are not a failure.
    pub warnings_max: Option<usize>,
    /// How to report the comments that disable nothing, if at all.
    pub unused_directives: Option<Severity>,
    /// Globs of the rules other tools run on TypeScript code. Without it, any rule that does not
    /// run here may be one of theirs.
    pub external_rules: Option<Vec<String>>,
}

impl LinterOptions {
    /// Whether another tool is known to run a rule, by its name in a comment.
    pub(crate) fn is_external(&self, name: &str) -> bool {
        self.external_rules.iter().flatten().any(|glob| fast_glob::glob_match(glob, name))
    }
}

#[derive(Debug)]
pub(crate) struct ConfiguredRule {
    pub(crate) name: &'static str,
    pub(crate) plugin: Plugin,
    pub(crate) reported_plugin: &'static str,
    pub(crate) severity: Severity,
    pub(crate) rule: Box<dyn Rule>,
}

/// A rule's position in [`rules::all`] and what to set it to.
type RuleSetting = (usize, Option<ConfiguredRule>);

#[derive(Debug)]
struct Override {
    files: Vec<String>,
    exclude_files: Vec<String>,
    rules: Vec<RuleSetting>,
}

/// One configuration file, before it is merged with the ones it extends.
#[derive(Debug)]
struct Layer {
    rules: Vec<RuleSetting>,
    overrides: Vec<Override>,
    ignore_patterns: Vec<String>,
}

/// The files being read through `extends`.
#[derive(Debug, Default)]
struct Loading {
    /// Canonical paths, from the first configuration to the current one.
    stack: Vec<PathBuf>,
    files_count: usize,
    /// From the lowest priority to the highest.
    layers: Vec<Layer>,
    options: LinterOptions,
}

impl Config {
    /// The rules of angular-eslint's `templateRecommended` that exist here, as errors.
    ///
    /// # Errors
    /// Never in practice: every rule accepts to have no options.
    pub fn recommended() -> Result<Self, ConfigError> {
        Self::from_json("{}")
    }

    /// Reads `{"rules": {"eqeqeq": ["error", {…}]}}`, with `extends`, `overrides`,
    /// `ignorePatterns` and `options` as in oxlint. A rule it does not name keeps the severity it has in
    /// [`Config::recommended`]. Paths are relative to the current directory.
    ///
    /// # Errors
    /// When the JSON, a rule's name, its severity, its options, a pattern or an extended file are
    /// not valid.
    pub fn from_json(json: &str) -> Result<Self, ConfigError> {
        Self::load(Path::new(""), json, Loading::default())
    }

    /// Like [`Config::from_json`] on a file, with paths relative to its directory.
    ///
    /// # Errors
    /// When the file cannot be read, or as [`Config::from_json`].
    pub fn from_file(path: &Path) -> Result<Self, ConfigError> {
        let json = read(path)?;
        let loading = Loading { stack: vec![path.canonicalize()?], ..Loading::default() };
        Self::load(path, &json, loading)
    }

    /// How many rules run on a file that no override matches.
    #[must_use]
    pub fn rules_count(&self) -> usize {
        self.rules.iter().flatten().count()
    }

    /// Whether `ignorePatterns` leaves a file out.
    #[must_use]
    pub fn is_ignored(&self, path: &Path) -> bool {
        let path = paths::absolute(path);
        path.starts_with(&self.root)
            && self.ignored.matched_path_or_any_parents(&path, false).is_ignore()
    }

    /// The rules to run on a file, its overrides applied.
    pub(crate) fn rules_for(&self, path: &Path) -> Vec<&ConfiguredRule> {
        let mut rules = self.rules.iter().map(Option::as_ref).collect::<Vec<_>>();
        if !self.overrides.is_empty() {
            let path = paths::absolute(path);
            let path = path.strip_prefix(&self.root).unwrap_or(&path).to_string_lossy();
            let matches =
                |globs: &[String]| globs.iter().any(|glob| fast_glob::glob_match(glob, &*path));
            let overrides = self.overrides.iter();
            for it in overrides.filter(|it| matches(&it.files) && !matches(&it.exclude_files)) {
                for (index, rule) in &it.rules {
                    if let Some(slot) = rules.get_mut(*index) {
                        *slot = rule.as_ref();
                    }
                }
            }
        }
        rules.into_iter().flatten().collect()
    }

    fn load(path: &Path, json: &str, mut loading: Loading) -> Result<Self, ConfigError> {
        load_layer(path, json, &mut loading)?;
        let directory = path.parent().unwrap_or(Path::new(""));
        let root = paths::absolute(directory);

        let mut rules =
            rules::all().map(|it| configure(it, None)).collect::<Result<Vec<_>, _>>()?;
        // As in oxlint, the patterns of an extended configuration are not inherited.
        let ignore_patterns = loading.layers.last().map(|layer| layer.ignore_patterns.as_slice());
        let ignored = paths::ignore_matcher(&root, ignore_patterns.unwrap_or_default())?;
        let mut overrides = Vec::new();
        for layer in loading.layers {
            for (index, rule) in layer.rules {
                if let Some(slot) = rules.get_mut(index) {
                    *slot = rule;
                }
            }
            overrides.extend(layer.overrides);
        }
        Ok(Self { root, rules, overrides, ignored, options: loading.options })
    }
}

/// Reads a configuration, the ones it extends first.
fn load_layer(path: &Path, json: &str, loading: &mut Loading) -> Result<(), ConfigError> {
    // Comments and trailing commas become spaces, which keeps the positions of the errors
    let mut json = json.to_owned();
    json_strip_comments::strip(&mut json).map_err(|_| ConfigError::StraySlash)?;
    let Value::Object(mut root) = serde_json::from_str(&json)? else {
        return Err(shape("the configuration", "an object"));
    };
    root.remove("$schema");
    let extends = strings(root.remove("extends"), "\"extends\"")?;
    let layer = Layer {
        rules: rule_settings(root.remove("rules"))?,
        overrides: overrides(root.remove("overrides"))?,
        ignore_patterns: strings(root.remove("ignorePatterns"), "\"ignorePatterns\"")?,
    };
    let options = root.remove("options");
    if let Some(key) = root.keys().next() {
        return Err(ConfigError::UnknownKey(key.clone()));
    }
    let directory = path.parent().unwrap_or(Path::new(""));
    for name in extends {
        if !name.contains('.') {
            return Err(ConfigError::NamedExtends(name));
        }
        extend(&directory.join(name), loading)?;
    }
    loading.layers.push(layer);
    set_options(options, &mut loading.options)?;
    Ok(())
}

fn extend(path: &Path, loading: &mut Loading) -> Result<(), ConfigError> {
    let in_file = |source: ConfigError| match source {
        ConfigError::Extended { .. }
        | ConfigError::CircularExtends(_)
        | ConfigError::ExtendsTooDeep
        | ConfigError::ExtendsTooMany => source,
        source => ConfigError::Extended { path: path.to_path_buf(), source: Box::new(source) },
    };
    let canonical = path.canonicalize().map_err(|error| in_file(error.into()))?;
    if loading.stack.contains(&canonical) {
        return Err(ConfigError::CircularExtends(path.to_path_buf()));
    }
    // The first configuration is in the stack and is not an extension.
    if loading.stack.len() > EXTENDS_DEPTH_MAX {
        return Err(ConfigError::ExtendsTooDeep);
    }
    loading.files_count += 1;
    if loading.files_count > EXTENDS_FILES_MAX {
        return Err(ConfigError::ExtendsTooMany);
    }
    let json = read(path).map_err(|error| in_file(error.into()))?;
    loading.stack.push(canonical);
    let result = load_layer(path, &json, loading).map_err(in_file);
    loading.stack.pop();
    result
}

fn read(path: &Path) -> Result<String, io::Error> {
    let mut json = String::new();
    File::open(path)?.take(SOURCE_BYTES_MAX as u64 + 1).read_to_string(&mut json)?;
    if json.len() > SOURCE_BYTES_MAX {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "the file is too large"));
    }
    Ok(json)
}

fn rule_settings(value: Option<Value>) -> Result<Vec<RuleSetting>, ConfigError> {
    let settings = match value {
        None => Map::new(),
        Some(Value::Object(settings)) => settings,
        Some(_) => return Err(shape("\"rules\"", "an object")),
    };
    for name in settings.keys() {
        if !rules::all().any(|definition| is_name_of(definition, name)) {
            return Err(ConfigError::UnknownRule(name.clone()));
        }
    }
    let mut rules = Vec::new();
    for (index, definition) in rules::all().enumerate() {
        let setting = settings.iter().find(|(name, _)| is_name_of(definition, name));
        if let Some((_, setting)) = setting {
            rules.push((index, configure(definition, Some(setting))?));
        }
    }
    Ok(rules)
}

fn set_options(value: Option<Value>, options: &mut LinterOptions) -> Result<(), ConfigError> {
    let settings = match value {
        None => return Ok(()),
        Some(Value::Object(settings)) => settings,
        Some(_) => return Err(shape("\"options\"", "an object")),
    };
    for (key, value) in settings {
        match key.as_str() {
            "denyWarnings" => {
                let flag = value.as_bool();
                options.deny_warnings =
                    flag.ok_or_else(|| shape("\"denyWarnings\"", "true or false"))?;
            }
            "maxWarnings" => {
                let limit = value.as_u64().and_then(|limit| usize::try_from(limit).ok());
                let limit = limit.ok_or_else(|| shape("\"maxWarnings\"", "a whole number"))?;
                options.warnings_max = Some(limit);
            }
            "reportUnusedDisableDirectives" => {
                options.unused_directives = severity("\"reportUnusedDisableDirectives\"", &value)?;
            }
            "externalRules" => {
                let globs = strings(Some(value), "\"externalRules\"")?;
                paths::validate(&globs)?;
                options.external_rules = Some(globs);
            }
            _ => return Err(ConfigError::UnknownKey(key)),
        }
    }
    Ok(())
}

fn overrides(value: Option<Value>) -> Result<Vec<Override>, ConfigError> {
    let items = match value {
        None => Vec::new(),
        Some(Value::Array(items)) => items,
        Some(_) => return Err(shape("\"overrides\"", "an array")),
    };
    let mut overrides = Vec::with_capacity(items.len());
    for item in items {
        let Value::Object(mut item) = item else {
            return Err(shape("an override", "an object"));
        };
        if !item.contains_key("files") {
            return Err(shape("an override", "given \"files\""));
        }
        overrides.push(Override {
            files: paths::globs(&strings(item.remove("files"), "\"files\"")?)?,
            exclude_files: paths::globs(&strings(
                item.remove("excludeFiles"),
                "\"excludeFiles\"",
            )?)?,
            rules: rule_settings(item.remove("rules"))?,
        });
        if let Some(key) = item.keys().next() {
            return Err(ConfigError::UnknownKey(key.clone()));
        }
    }
    Ok(overrides)
}

/// The array of strings at `at`, empty without it.
fn strings(value: Option<Value>, at: &str) -> Result<Vec<String>, ConfigError> {
    let invalid = || shape(at, "an array of strings");
    let items = match value {
        None => Vec::new(),
        Some(Value::Array(items)) => items,
        Some(_) => return Err(invalid()),
    };
    items
        .into_iter()
        .map(|item| match item {
            Value::String(item) => Ok(item),
            _ => Err(invalid()),
        })
        .collect()
}

/// The rule as set, or `None` when it is off.
fn configure(
    definition: &RuleDefinition,
    setting: Option<&Value>,
) -> Result<Option<ConfiguredRule>, ConfigError> {
    let (level, options) = match setting {
        None => (None, [].as_slice()),
        Some(Value::Array(items)) => match items.as_slice() {
            [level, options @ ..] => (Some(level), options),
            [] => return Err(shape(definition.name, "a severity, or [severity, options]")),
        },
        Some(level) => (Some(level), [].as_slice()),
    };
    let severity = match level {
        None => definition.is_recommended.then_some(Severity::Error),
        Some(level) => severity(definition.name, level)?,
    };
    if severity.is_none() && options.is_empty() {
        return Ok(None);
    }
    let rule = match (&definition.build, options) {
        (Build::Listed(build), options) => build(options),
        (Build::Named(build), []) => build(&Map::new()),
        (Build::Named(build), [Value::Object(options)]) => build(options),
        (Build::Named(_), _) => {
            return Err(shape(definition.name, "given its options as one object"));
        }
    };
    let rule = rule.map_err(|problem| ConfigError::Options { rule: definition.name, problem })?;
    let RuleDefinition { name, plugin, .. } = *definition;
    let reported_plugin = definition.reported_plugin();
    Ok(severity.map(|severity| ConfiguredRule { name, plugin, reported_plugin, severity, rule }))
}

fn severity(at: &str, level: &Value) -> Result<Option<Severity>, ConfigError> {
    let level = match level.as_u64() {
        Some(0) => Some(Level(None)),
        Some(1) => Some(Level(Some(Severity::Warning))),
        Some(2) => Some(Level(Some(Severity::Error))),
        _ => level.as_str().and_then(Level::from_name),
    };
    let level = level.ok_or_else(|| shape(at, "set to \"off\", \"warn\" or \"error\""))?;
    Ok(level.0)
}

/// A severity to report something with, or none not to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Level(pub Option<Severity>);

impl Level {
    /// Reads the names of oxlint and ESLint.
    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "off" | "allow" => Some(Self(None)),
            "warn" => Some(Self(Some(Severity::Warning))),
            "error" | "deny" => Some(Self(Some(Severity::Error))),
            _ => None,
        }
    }
}

/// Whether a configuration may name a rule so: without its plugin, or as ESLint does.
fn is_name_of(definition: &RuleDefinition, name: &str) -> bool {
    if definition.needs_plugin() {
        return name != definition.name && definition.is_named(name);
    }
    name == definition.name
        || name.strip_prefix(REPORTED_PREFIX) == Some(definition.name)
        || definition.is_named(name)
        || (definition.plugin == Plugin::Template && rule_name(name) == definition.name)
}

/// The name of a rule for templates without its plugin.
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
        rules_of(&config, "a.html")
    }

    fn rules_of(config: &Config, path: &str) -> Vec<(&'static str, Severity)> {
        config.rules_for(Path::new(path)).iter().map(|rule| (rule.name, rule.severity)).collect()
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
    fn reads_comments_and_trailing_commas_as_oxlint_does() {
        let json = r#"{
            // The backend sends numbers as strings
            "rules": {
                /* "banana-in-box": "warn", */
                "eqeqeq": "off", # as in the old configuration
                "no-restricted-syntax": ["error", "Element[name='a//b,}']",],
            },
        }"#;
        let expected =
            ["banana-in-box", "no-negated-async", "no-restricted-syntax", "prefer-control-flow"];
        assert_eq!(enabled(json), expected.map(|name| (name, Severity::Error)));
    }

    #[test]
    fn applies_overrides_in_order_to_the_files_they_match() {
        let json = r#"{ "overrides": [
            { "files": ["*.html"], "excludeFiles": ["legacy/**"], "rules": {
                "banana-in-box": "off",
                "button-has-type": "warn"
            } },
            { "files": ["./src/*.html"], "rules": { "banana-in-box": "warn" } }
        ] }"#;
        let config = Config::from_json(json).unwrap();
        let names = |path| {
            let rules = rules_of(&config, path);
            let rules = rules
                .into_iter()
                .filter(|(name, _)| matches!(*name, "banana-in-box" | "button-has-type"));
            rules.collect::<Vec<_>>()
        };
        let banana = |severity| ("banana-in-box", severity);
        let button = ("button-has-type", Severity::Warning);
        assert_eq!(names("app/a.html"), [button]);
        assert_eq!(names("src/a.html"), [banana(Severity::Warning), button]);
        assert_eq!(names("./src/a.html"), [banana(Severity::Warning), button]);
        assert_eq!(names("legacy/a.html"), [banana(Severity::Error)]);
        assert_eq!(names("app/a.component.ts"), [banana(Severity::Error)]);
    }

    #[test]
    fn ignores_files_as_gitignore_does() {
        let json =
            r#"{ "ignorePatterns": ["dist", "*.min.html", "!kept.min.html", "/root.html"] }"#;
        let config = Config::from_json(json).unwrap();
        for path in ["dist/a.html", "src/dist/a.html", "src/a.min.html", "root.html"] {
            assert!(config.is_ignored(Path::new(path)), "{path}");
        }
        for path in ["src/a.html", "kept.min.html", "src/root.html", "../dist/a.html"] {
            assert!(!config.is_ignored(Path::new(path)), "{path}");
        }
    }

    #[test]
    fn explains_what_is_wrong() {
        let cases = [
            "[]",
            "{",
            "{ // a\n  'rules': {} }",
            "{ /* a",
            "{ / }",
            r#"{ "plugins": [] }"#,
            r#"{ "extends": "a.json" }"#,
            r#"{ "extends": ["recommended"] }"#,
            r#"{ "ignorePatterns": ["../dist"] }"#,
            r#"{ "overrides": {} }"#,
            r#"{ "overrides": [{ "rules": {} }] }"#,
            r#"{ "overrides": [{ "files": ["{a"] }] }"#,
            r#"{ "overrides": [{ "files": [], "env": {} }] }"#,
            r#"{ "options": [] }"#,
            r#"{ "options": { "denyWarnings": 1 } }"#,
            r#"{ "options": { "maxWarnings": -1 } }"#,
            r#"{ "options": { "reportUnusedDisableDirectives": true } }"#,
            r#"{ "options": { "externalRules": "no-console" } }"#,
            r#"{ "options": { "externalRules": ["{a"] } }"#,
            r#"{ "options": { "typeAware": true } }"#,
            r#"{ "rules": [] }"#,
            r#"{ "rules": { "not-a-rule": "error" } }"#,
            r#"{ "rules": { "eqeqeq": "fatal" } }"#,
            r#"{ "rules": { "eqeqeq": ["error", {}, {}] } }"#,
            r#"{ "rules": { "eqeqeq": ["error", { "allowNull": true }] } }"#,
            r#"{ "rules": { "eqeqeq": ["error", { "allowNullOrUndefined": 1 }] } }"#,
            r#"{ "rules": { "banana-in-box": ["error", { "a": 1 }] } }"#,
            r#"{ "rules": { "button-has-type": ["error", { "ignoreWithDirectives": ["/(?=x)/"] }] } }"#,
            r#"{ "rules": { "button-has-type": ["error", { "ignoreWithDirectives": ["/x/y"] }] } }"#,
            r#"{ "rules": { "prefer-static-string-properties": ["error", { "ignore": [1] }] } }"#,
            r#"{ "rules": { "prefer-contextual-for-variables": ["error", { "allowedAliases": [] }] } }"#,
            r#"{ "rules": { "prefer-contextual-for-variables": ["error", { "allowedAliases": { "$i": ["i"] } }] } }"#,
        ];
        let errors =
            cases.map(|json| format!("{json}\n  {}", Config::from_json(json).unwrap_err()));
        insta::assert_snapshot!(errors.join("\n"));
    }
}
