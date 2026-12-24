//! Upper bounds on the input, checked before it is parsed.

use crate::SyntaxError;

/// Largest file or template accepted.
pub const SOURCE_BYTES_MAX: usize = 4 * 1024 * 1024;

/// Largest expression accepted. The TypeScript parser recurses on operators as well as on
/// brackets (`!!!!a`), so the length is what bounds its stack.
pub const EXPRESSION_BYTES_MAX: usize = 16 * 1024;

/// Deepest nesting of `(`, `[` and `{` accepted.
pub const NESTING_DEPTH_MAX: usize = 256;

/// Longest chain of constants followed to know what is in a `${}`.
pub const CONSTANT_CHAIN_MAX: usize = 32;

/// Stack a thread needs to parse and lint any input within the limits above.
pub const STACK_BYTES_MIN: usize = 64 * 1024 * 1024;

/// Checks `source` against the size and nesting limits.
///
/// Brackets in text and strings count too: this runs before anything is tokenized.
///
/// # Errors
/// When a limit is exceeded.
pub fn check(source: &str) -> Result<(), SyntaxError> {
    if source.len() > SOURCE_BYTES_MAX {
        return Err(SyntaxError::SourceTooLong { bytes: source.len() });
    }
    let mut depth = 0_usize;
    for byte in source.bytes() {
        match byte {
            b'(' | b'[' | b'{' => depth += 1,
            b')' | b']' | b'}' => depth = depth.saturating_sub(1),
            _ => {}
        }
        if depth > NESTING_DEPTH_MAX {
            return Err(SyntaxError::NestingTooDeep);
        }
    }
    Ok(())
}
