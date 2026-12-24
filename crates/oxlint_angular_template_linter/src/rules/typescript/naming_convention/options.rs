use super::{
    Convention, Format, Match, NamingConvention, Options, Subjects, Underscore, Value, compile,
    flag, known_options, names, text,
};

/// What a name must have for a convention to be for it. A bit for each, by weight.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Modifiers(u32);

const NAMES: [(&str, Modifiers); 16] = [
    ("const", Modifiers::CONST),
    ("readonly", Modifiers::READONLY),
    ("static", Modifiers::STATIC),
    ("public", Modifiers::PUBLIC),
    ("protected", Modifiers::PROTECTED),
    ("private", Modifiers::PRIVATE),
    ("#private", Modifiers::HASH_PRIVATE),
    ("abstract", Modifiers::ABSTRACT),
    ("destructured", Modifiers::DESTRUCTURED),
    ("global", Modifiers::GLOBAL),
    ("exported", Modifiers::EXPORTED),
    ("requiresQuotes", Modifiers::REQUIRES_QUOTES),
    ("override", Modifiers::OVERRIDE),
    ("async", Modifiers::ASYNC),
    ("default", Modifiers::DEFAULT),
    ("namespace", Modifiers::NAMESPACE),
];

impl Modifiers {
    pub(super) const NONE: Self = Self(0);
    pub(super) const CONST: Self = Self(1);
    pub(super) const READONLY: Self = Self(1 << 1);
    pub(super) const STATIC: Self = Self(1 << 2);
    pub(super) const PUBLIC: Self = Self(1 << 3);
    pub(super) const PROTECTED: Self = Self(1 << 4);
    pub(super) const PRIVATE: Self = Self(1 << 5);
    pub(super) const HASH_PRIVATE: Self = Self(1 << 6);
    pub(super) const ABSTRACT: Self = Self(1 << 7);
    pub(super) const DESTRUCTURED: Self = Self(1 << 8);
    pub(super) const GLOBAL: Self = Self(1 << 9);
    pub(super) const EXPORTED: Self = Self(1 << 10);
    pub(super) const REQUIRES_QUOTES: Self = Self(1 << 12);
    pub(super) const OVERRIDE: Self = Self(1 << 13);
    pub(super) const ASYNC: Self = Self(1 << 14);
    pub(super) const DEFAULT: Self = Self(1 << 15);
    pub(super) const NAMESPACE: Self = Self(1 << 16);

    pub(super) fn contain(self, others: Self) -> bool {
        self.0 & others.0 == others.0
    }

    pub(super) fn with(self, is_there: bool, others: Self) -> Self {
        if is_there { Self(self.0 | others.0) } else { self }
    }
}

const TYPE_MEMBER: &[&str] = &["public", "readonly", "requiresQuotes"];
const ACCESSOR: &[&str] =
    &["abstract", "private", "protected", "public", "requiresQuotes", "static", "override"];
const CLASS_METHOD: &[&str] = &[
    "abstract",
    "private",
    "#private",
    "protected",
    "public",
    "requiresQuotes",
    "static",
    "override",
    "async",
];
const MEMBER: &[&str] = &[
    "abstract",
    "private",
    "#private",
    "protected",
    "public",
    "readonly",
    "requiresQuotes",
    "static",
    "override",
    "async",
];
const CLASS_PROPERTY: &[&str] = &[
    "abstract",
    "private",
    "#private",
    "protected",
    "public",
    "readonly",
    "requiresQuotes",
    "static",
    "override",
];

/// What a `selector` can be, with the modifiers it takes when it is alone.
const SELECTORS: [(&str, Subjects, &[&str]); 26] = [
    ("default", Subjects::DEFAULT, &[]),
    ("variableLike", Subjects::VARIABLE_LIKE, &["async"]),
    ("variable", Subjects::VARIABLE, &["const", "destructured", "exported", "global", "async"]),
    ("function", Subjects::FUNCTION, &["exported", "global", "async"]),
    ("parameter", Subjects::PARAMETER, &["destructured"]),
    ("memberLike", Subjects::MEMBER_LIKE, MEMBER),
    ("classProperty", Subjects::CLASS_PROPERTY, CLASS_PROPERTY),
    ("objectLiteralProperty", Subjects::OBJECT_LITERAL_PROPERTY, &["public", "requiresQuotes"]),
    ("typeProperty", Subjects::TYPE_PROPERTY, TYPE_MEMBER),
    (
        "parameterProperty",
        Subjects::PARAMETER_PROPERTY,
        &["private", "protected", "public", "readonly"],
    ),
    ("property", Subjects::PROPERTY, MEMBER),
    ("classMethod", Subjects::CLASS_METHOD, CLASS_METHOD),
    (
        "objectLiteralMethod",
        Subjects::OBJECT_LITERAL_METHOD,
        &["public", "requiresQuotes", "async"],
    ),
    ("typeMethod", Subjects::TYPE_METHOD, &["public", "requiresQuotes"]),
    ("method", Subjects::METHOD, CLASS_METHOD),
    ("classicAccessor", Subjects::CLASSIC_ACCESSOR, ACCESSOR),
    ("autoAccessor", Subjects::AUTO_ACCESSOR, ACCESSOR),
    ("accessor", Subjects::ACCESSOR, ACCESSOR),
    ("enumMember", Subjects::ENUM_MEMBER, &["requiresQuotes"]),
    ("typeLike", Subjects::TYPE_LIKE, &["abstract", "exported"]),
    ("class", Subjects::CLASS, &["abstract", "exported"]),
    ("interface", Subjects::INTERFACE, &["exported"]),
    ("typeAlias", Subjects::TYPE_ALIAS, &["exported"]),
    ("enum", Subjects::ENUM, &["exported"]),
    ("typeParameter", Subjects::TYPE_PARAMETER, &[]),
    ("import", Subjects::IMPORT, &["default", "namespace"]),
];

impl NamingConvention {
    pub(crate) fn new(options: &[Value]) -> Result<Self, String> {
        let mut conventions = Vec::new();
        for option in options {
            let options = option.as_object().ok_or("takes objects with a \"selector\"")?;
            conventions.extend(Convention::all(options)?);
        }
        if options.is_empty() {
            conventions = defaults();
        }
        conventions.sort_by_key(|it| {
            let weight = (it.filter.is_some(), it.modifiers.0);
            (it.subjects.precedence(), std::cmp::Reverse(weight))
        });
        Ok(Self { conventions })
    }
}

/// What typescript-eslint asks for without options.
fn defaults() -> Vec<Convention> {
    let convention = |subjects, formats: &[Format], underscore| Convention {
        subjects,
        modifiers: Modifiers::NONE,
        filter: None,
        leading: underscore,
        trailing: underscore,
        prefixes: Vec::new(),
        suffixes: Vec::new(),
        custom: None,
        formats: formats.to_vec(),
    };
    let allowed = Some(Underscore::Allow);
    vec![
        convention(Subjects::DEFAULT, &[Format::Camel], allowed),
        convention(Subjects::IMPORT, &[Format::Camel, Format::Pascal], None),
        convention(Subjects::VARIABLE, &[Format::Camel, Format::Upper], allowed),
        convention(Subjects::TYPE_LIKE, &[Format::Pascal], None),
    ]
}

impl Convention {
    /// One for each selector of an object of options.
    fn all(options: &Options) -> Result<Vec<Self>, String> {
        if options.contains_key("types") {
            return Err("\"types\" needs the types of the code, which are not read".to_owned());
        }
        known_options(
            options,
            &[
                "selector",
                "modifiers",
                "filter",
                "format",
                "leadingUnderscore",
                "trailingUnderscore",
                "prefix",
                "suffix",
                "custom",
                "failureMessage",
            ],
        )?;
        text(options, "failureMessage")?;
        let is_list = options.get("selector").is_some_and(Value::is_array);
        let selectors = if is_list {
            names(options, "selector")?
        } else {
            vec![text(options, "selector")?.ok_or("needs a \"selector\"")?]
        };
        let selectors = selectors
            .iter()
            .map(|selector| {
                let known = SELECTORS.iter().find(|(name, ..)| name == selector);
                known.ok_or_else(|| format!("unknown selector \"{selector}\""))
            })
            .collect::<Result<Vec<_>, _>>()?;
        let only = selectors.first().filter(|(name, ..)| !is_list && *name != "default");
        let affixes = |option| match names(options, option)? {
            affixes if affixes.iter().any(String::is_empty) => {
                Err(format!("\"{option}\" must not have an empty name"))
            }
            affixes => Ok(affixes),
        };
        let convention = Self {
            subjects: Subjects::DEFAULT,
            modifiers: modifiers(options, only.map(|(name, _, modifiers)| (*name, *modifiers)))?,
            filter: match options.get("filter") {
                Some(Value::String(regex)) => Some(Match::new("filter", regex, true)?),
                _ => Match::of(options, "filter")?,
            },
            leading: Underscore::of(options, "leadingUnderscore")?,
            trailing: Underscore::of(options, "trailingUnderscore")?,
            prefixes: affixes("prefix")?,
            suffixes: affixes("suffix")?,
            custom: Match::of(options, "custom")?,
            formats: formats(options)?,
        };
        let subjects = selectors.iter().map(|(_, subjects, _)| *subjects);
        Ok(subjects.map(|subjects| Self { subjects, ..convention.clone() }).collect())
    }
}

/// The modifiers, among those of the selector with that name when it is the only one.
fn modifiers(options: &Options, only: Option<(&str, &[&str])>) -> Result<Modifiers, String> {
    let mut modifiers = Modifiers::NONE;
    for written in names(options, "modifiers")? {
        if written == "unused" {
            return Err("the modifier \"unused\" is not supported".to_owned());
        }
        let known = NAMES.iter().find(|(name, _)| *name == written);
        let (name, modifier) = known.ok_or_else(|| format!("unknown modifier \"{written}\""))?;
        if let Some((selector, accepted)) = only
            && !accepted.contains(name)
        {
            return Err(format!("\"{selector}\" does not take the modifier \"{name}\""));
        }
        modifiers = modifiers.with(true, *modifier);
    }
    Ok(modifiers)
}

fn formats(options: &Options) -> Result<Vec<Format>, String> {
    match options.get("format") {
        None => Err("needs a \"format\", which may be null".to_owned()),
        Some(Value::Null) => Ok(Vec::new()),
        Some(_) => {
            let formats = names(options, "format")?.into_iter();
            let format =
                |name: String| Format::from_name(&name).ok_or(format!("unknown format \"{name}\""));
            formats.map(format).collect()
        }
    }
}

impl Match {
    fn of(options: &Options, option: &str) -> Result<Option<Self>, String> {
        let Some(value) = options.get(option) else { return Ok(None) };
        let invalid = || format!("\"{option}\" must have a \"regex\" and a \"match\"");
        let options = value.as_object().ok_or_else(invalid)?;
        known_options(options, &["regex", "match"])?;
        if !options.contains_key("match") {
            return Err(invalid());
        }
        let regex = text(options, "regex")?.ok_or_else(invalid)?;
        Self::new(option, &regex, flag(options, "match", true)?).map(Some)
    }

    fn new(option: &str, regex: &str, is_wanted: bool) -> Result<Self, String> {
        let regex = compile(regex, "u").map_err(|error| format!("\"{option}\": {error}"))?;
        Ok(Self { regex, is_wanted })
    }
}

impl Underscore {
    fn of(options: &Options, option: &str) -> Result<Option<Self>, String> {
        let Some(written) = text(options, option)? else { return Ok(None) };
        Ok(Some(match written.as_str() {
            "forbid" => Self::Forbid,
            "allow" => Self::Allow,
            "require" => Self::Require,
            "requireDouble" => Self::RequireDouble,
            "allowDouble" => Self::AllowDouble,
            "allowSingleOrDouble" => Self::AllowSingleOrDouble,
            _ => return Err(format!("\"{option}\" does not take \"{written}\"")),
        }))
    }
}

#[cfg(test)]
#[path = "options_tests.rs"]
mod tests;
