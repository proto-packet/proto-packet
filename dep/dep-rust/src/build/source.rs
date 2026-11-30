use crate::DecodeError;
use crate::io::check_nested_levels;

/// A value written as a field, an element or a case, without the native value of its type.
///
/// # Note
/// - Every type that can be an element is the source of itself.
/// - A source can also be borrowed data with the same encoding. (ex: a `&str` for a `string`)
/// - The builder of a message is also a source of the message.
/// - A builder is a struct of sources, so it is written with no native value.
/// - So nothing is allocated or copied before the bytes of a builder are written.
/// - Each function has `source` in its name, so it shares no name with another trait of the type.
pub trait Source {
    /// The size of every encoded value, or `None` for a variable-size type.
    const SIZE: Option<usize>;

    /// The most levels a value has, counting itself, or `None` for values with no most.
    ///
    /// # Note
    /// - The builder of a struct that holds itself has no most levels.
    /// - A struct, a message or a variant is a level. (see [crate::io::MAX_NESTED_LEVELS])
    /// - A value in a struct, a message or a variant is a level below it.
    const LEVELS: Option<usize>;

    /// If a value is a bit, which an array stores 8 to a byte. (see [crate::io::Element::IS_BIT])
    const IS_BIT: bool = false;

    /// If a value is never all zeros or no bytes, so an optional value has no presence byte.
    ///
    /// # Note
    /// - The same as for an element. (see [crate::io::Element::IS_NEVER_ZERO])
    const IS_NEVER_ZERO: bool = false;

    /// Gets the length of the encoded value, with every level left for it.
    ///
    /// # Errors
    /// Returns an error if the value can't be encoded.
    fn source_len(&self) -> Result<usize, DecodeError>;

    /// Gets the length of the encoded value, with the `levels` that are left for it.
    ///
    /// # Note
    /// - A value gets its length before it is written, so a writer checks its levels here.
    /// - A struct, a message or a variant needs one of the `levels`, & a value in it has one less.
    /// - The default checks the most levels of the type, & then gets the length.
    /// - The default is all a type needs when every value fits wherever its type does.
    /// - A type that counts the levels of a value replaces the default.
    /// - A type whose values have no most levels replaces it too, since the default rejects them.
    ///
    /// # Errors
    /// Returns an error if the value can't be encoded, or if it needs more than the `levels`.
    #[inline]
    fn source_len_nested(&self, levels: usize) -> Result<usize, DecodeError> {
        match Self::LEVELS {
            Some(most) => {
                check_nested_levels(levels, most)?;
                self.source_len()
            }
            None => Err(DecodeError::NestedTooDeep),
        }
    }

    /// Writes the encoded value to the start of the `target`. Returns its length.
    ///
    /// # Errors
    /// Returns an error if the value can't be encoded.
    ///
    /// # Safety
    /// The encoded value must be within the `target`.
    unsafe fn encode_source_unchecked(&self, target: &mut [u8]) -> usize;

    /// Writes the encoded `sources` to the start of the `target`. Returns their length.
    ///
    /// # Note
    /// - The sources are written back to back, which the values of a fixed size are.
    /// - A type overrides this when it can write its values faster together than one at a time.
    /// - A number whose bytes are its value overrides it, so its values are copied.
    ///
    /// # Errors
    /// Returns an error if a value can't be encoded.
    ///
    /// # Safety
    /// The encoded values must be within the `target`.
    unsafe fn encode_sources_unchecked(sources: &[Self], target: &mut [u8]) -> usize
    where
        Self: Sized,
    {
        let mut end: usize = 0;
        for source in sources {
            let target: &mut [u8] = unsafe { target.get_unchecked_mut(end..) };
            end += unsafe { source.encode_source_unchecked(target) };
        }
        end
    }
}
