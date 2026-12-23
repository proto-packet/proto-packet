use crate::io::Element;

/// Checks if the type `T` is stored the way code that was generated for it expects.
///
/// # Note
/// - The type is of a dependency, whose crate can be generated from another version of its schema.
/// - Each parameter is what a const of the [Element] impl was when the code was generated.
/// - The consts are different for a struct, a message, an enum and a variant.
#[must_use]
pub const fn is_stored_as<T>(
    size: Option<usize>,
    levels: Option<usize>,
    is_never_zero: bool,
    is_ordered_by_bytes: bool,
    is_plain: bool,
) -> bool
where
    T: Element,
{
    is_same(T::SIZE, size)
        && is_same(T::LEVELS, levels)
        && T::IS_NEVER_ZERO == is_never_zero
        && T::IS_ORDERED_BY_BYTES == is_ordered_by_bytes
        && T::IS_PLAIN == is_plain
}

/// Checks if `a` and `b` are the same, since `==` of an [Option] isn't const.
const fn is_same(a: Option<usize>, b: Option<usize>) -> bool {
    match (a, b) {
        (Some(a), Some(b)) => a == b,
        (None, None) => true,
        _ => false,
    }
}
