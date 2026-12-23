use crate::Error;
use crate::io::MAX_NESTED_LEVELS;

/// The levels that are left for a value in a struct or a message that nothing holds.
pub(crate) const FIELD_LEVELS: usize = MAX_NESTED_LEVELS - 1;

/// Checks a value of the `depth` fits in the `levels` that are left for it.
///
/// # Errors
/// Returns an error if the `depth` is more than the `levels`.
#[inline]
pub const fn check_nested_levels(levels: usize, depth: usize) -> Result<(), Error> {
    if depth > levels {
        Err(Error::NestedTooDeep)
    } else {
        Ok(())
    }
}

/// Checks if every value of a type with the `most` levels fits in the `levels` left for it.
///
/// # Note
/// - The levels of a value that fits don't need to be counted.
/// - A type whose values have no most levels has `None`.
#[inline]
#[must_use]
pub(crate) const fn is_within_levels(levels: usize, most: Option<usize>) -> bool {
    matches!(most, Some(most) if most <= levels)
}

/// Gets the most levels of a value that holds values with the `a` and the `b` most levels.
///
/// # Note
/// - The value isn't a level itself. (ex: a map with its keys and its values)
#[must_use]
pub(crate) const fn most_levels(a: Option<usize>, b: Option<usize>) -> Option<usize> {
    match (a, b) {
        (Some(a), Some(b)) => Some(if a > b { a } else { b }),
        _ => None,
    }
}
