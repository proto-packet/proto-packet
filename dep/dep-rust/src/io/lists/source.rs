use crate::Error;
use crate::io::Element;
use crate::support::check_nested_levels;

/// A value that is written as a value of its native type.
///
/// # Note
/// - Every native type is the source of itself.
/// - A source can also be borrowed data with the same encoding. (ex: a `str` for a `String`)
/// - A builder is a source of its native type, so it is written with no native value.
/// - So nothing is allocated or copied before the bytes of a builder are written.
/// - Each function has `source` in its name, so it shares no name with another trait of the type.
///
/// # Safety
/// - A write of the value writes the length that [Source::source_len] gives.
/// - A length that [Source::source_len_nested] gives is that length too.
/// - When `Self::Native::SIZE` is `Some(size)`, [Source::source_len] must return `Ok(size)`.
/// - [Source::encode_sources_unchecked] writes each source as a write of it does.
/// - Each write of the value writes the same bytes.
/// - The bytes are a valid encoding of a value of the [Source::Native] type.
/// - The bytes that [Source::source_bytes] gives are the bytes a write of the value writes.
/// - When the source is ordered for a set or a map, its `Ord` must match [Source::Native].
pub unsafe trait Source {
    /// The type whose encoding the source writes.
    type Native: Element;

    /// Gets the length of the encoded value, with every level left for it.
    ///
    /// # Errors
    /// Returns an error if the value can't be encoded.
    fn source_len(&self) -> Result<usize, Error>;

    /// Gets the length of the encoded value, with the `levels` that are left for it.
    ///
    /// # Note
    /// - A value gets its length before it is written, so a writer checks its levels here.
    /// - A struct, a message or a variant needs one of the `levels`, and a value in it has one
    ///   less.
    /// - The default checks the most levels of the native type, and then gets the length.
    /// - The default is all a type needs when every value fits wherever its type does.
    /// - A type that counts the levels of a value replaces the default.
    /// - A type whose values have no most levels replaces it too, since the default rejects them.
    ///
    /// # Errors
    /// Returns an error if the value can't be encoded, or if it needs more than the `levels`.
    #[inline]
    fn source_len_nested(&self, levels: usize) -> Result<usize, Error> {
        match Self::Native::LEVELS {
            Some(most) => {
                check_nested_levels(levels, most)?;
                self.source_len()
            }
            None => Err(Error::NestedTooDeep),
        }
    }

    /// Gets the encoded value, when the value already is its encoding.
    ///
    /// # Note
    /// - A value that is its encoding is set without being written first. (ex: a string)
    #[inline]
    fn source_bytes(&self) -> Option<&[u8]> {
        None
    }

    /// Writes the encoded value to the start of the `target`. Returns its length.
    ///
    /// # Safety
    /// The length of the value is `Ok`, and is at most the length of the `target`.
    unsafe fn encode_source_unchecked(&self, target: &mut [u8]) -> usize;

    /// Writes the encoded `sources` back to back to the start of the `target`. Returns their length.
    ///
    /// # Note
    /// - A type overrides this when it can write its values faster together than one at a time.
    /// - A number whose bytes are its value overrides it, so its values are copied.
    ///
    /// # Safety
    /// The length of each value is `Ok`, and their sum is at most the length of the `target`.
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

/// A borrow of a source is written like the source.
unsafe impl<S> Source for &S
where
    S: Source + ?Sized,
{
    type Native = S::Native;

    #[inline]
    fn source_len(&self) -> Result<usize, Error> {
        S::source_len(self)
    }

    #[inline]
    fn source_len_nested(&self, levels: usize) -> Result<usize, Error> {
        S::source_len_nested(self, levels)
    }

    #[inline]
    fn source_bytes(&self) -> Option<&[u8]> {
        S::source_bytes(self)
    }

    #[inline]
    unsafe fn encode_source_unchecked(&self, target: &mut [u8]) -> usize {
        unsafe { S::encode_source_unchecked(self, target) }
    }
}
