/// The shape of a name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Format {
    Camel,
    StrictCamel,
    Pascal,
    StrictPascal,
    Snake,
    Upper,
}

const NAMES: [(Format, &str); 6] = [
    (Format::Camel, "camelCase"),
    (Format::StrictCamel, "strictCamelCase"),
    (Format::Pascal, "PascalCase"),
    (Format::StrictPascal, "StrictPascalCase"),
    (Format::Snake, "snake_case"),
    (Format::Upper, "UPPER_CASE"),
];

impl Format {
    pub(super) fn from_name(name: &str) -> Option<Self> {
        NAMES.iter().find(|(_, it)| *it == name).map(|(format, _)| *format)
    }

    pub(super) fn name(self) -> &'static str {
        NAMES.iter().find(|(format, _)| *format == self).map_or("", |(_, name)| name)
    }

    pub(super) fn accepts(self, name: &str) -> bool {
        let Some(first) = name.chars().next() else { return true };
        // Characters without a case are both
        let is_upper = first.to_uppercase().eq([first]);
        let is_lower = first.to_lowercase().eq([first]);
        match self {
            Self::Camel => is_lower && !name.contains('_'),
            Self::StrictCamel => is_lower && has_strict_humps(name, false),
            Self::Pascal => is_upper && !name.contains('_'),
            Self::StrictPascal => is_upper && has_strict_humps(name, true),
            Self::Snake => name.to_lowercase() == name && has_single_underscores(name),
            Self::Upper => name.to_uppercase() == name && has_single_underscores(name),
        }
    }
}

/// Whether no two capitals follow each other. `is_upper` tells what the first character is.
fn has_strict_humps(name: &str, mut is_upper: bool) -> bool {
    if name.starts_with('_') {
        return false;
    }
    name.chars().skip(1).all(|character| {
        let is_capital =
            character.to_uppercase().eq([character]) && !character.to_lowercase().eq([character]);
        let follows = character != '_' && !(is_upper && is_capital);
        is_upper = is_capital;
        follows
    })
}

fn has_single_underscores(name: &str) -> bool {
    !name.starts_with('_') && !name.ends_with('_') && !name.contains("__")
}
