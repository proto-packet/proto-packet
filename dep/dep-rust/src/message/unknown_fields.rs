use crate::message::{FieldRef, MessageRef};

/// The fields of a message that its type doesn't have.
///
/// # Note
/// - A decoded message keeps the fields it doesn't know, so it writes them back unchanged.
/// - The fields are in the order of their tag numbers.
#[must_use]
#[derive(Clone, Ord, PartialOrd, Eq, PartialEq, Hash, Debug, Default)]
pub struct UnknownFields {
    fields: Vec<(u16, Vec<u8>)>,
}

impl UnknownFields {
    //! Construction

    /// Creates the fields of the `message` whose tag number isn't one of the `known_tags`.
    ///
    /// # Note
    /// - A message mostly has no unknown fields, so the function is cold & isn't inlined.
    /// - A decoder calls it only for a message with more fields than the ones it decoded.
    ///
    /// # Safety
    /// The `known_tags` must be from smallest to largest.
    #[cold]
    #[inline(never)]
    pub unsafe fn decode_unchecked(message: MessageRef<'_>, known_tags: &[u16]) -> Self {
        debug_assert!(known_tags.is_sorted());

        let fields: Vec<(u16, Vec<u8>)> = message
            .iter()
            .filter(|field: &FieldRef<'_>| known_tags.binary_search(&field.tag()).is_err())
            .map(|field: FieldRef<'_>| (field.tag(), field.value().to_vec()))
            .collect();
        Self { fields }
    }
}

impl UnknownFields {
    //! Fields

    /// Gets the number of fields.
    #[must_use]
    pub const fn len(&self) -> usize {
        self.fields.len()
    }

    /// Checks if there are no fields.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.fields.is_empty()
    }

    /// Gets the number of fields with a high tag.
    #[must_use]
    pub fn high_len(&self) -> usize {
        let low: usize = self
            .fields
            .partition_point(|(tag, _): &(u16, Vec<u8>)| MessageRef::is_bit_tag(*tag));
        self.fields.len() - low
    }

    /// Gets the tag number & the bytes of the value of each field.
    pub(crate) const fn as_slice(&self) -> &[(u16, Vec<u8>)] {
        self.fields.as_slice()
    }

    /// Gets an iterator of the fields, in the order of the tag numbers.
    pub fn iter(&self) -> impl ExactSizeIterator<Item = FieldRef<'_>> {
        self.fields
            .iter()
            .map(|(tag, value): &(u16, Vec<u8>)| FieldRef::new(*tag, value.as_slice()))
    }

    /// Checks if the fields are every field of the `message` whose tag isn't in the `known_tags`.
    ///
    /// # Note
    /// - The `known_tags` are from smallest to largest.
    #[must_use]
    pub fn is_unknown_of(&self, message: MessageRef<'_>, known_tags: &[u16]) -> bool {
        self.iter().eq(message
            .iter()
            .filter(|field: &FieldRef<'_>| known_tags.binary_search(&field.tag()).is_err()))
    }

    /// Adds the field with the `tag` & the encoded `value`, in the order of the tag numbers.
    ///
    /// Returns `false` if there already is a field with the `tag`.
    ///
    /// # Note
    /// - The type of the message has no field with the `tag`.
    #[cfg(feature = "serde")]
    pub(crate) fn add_field(&mut self, tag: u16, value: Vec<u8>) -> bool {
        match self
            .fields
            .binary_search_by_key(&tag, |(field, _): &(u16, Vec<u8>)| *field)
        {
            Ok(_) => false,
            Err(index) => {
                self.fields.insert(index, (tag, value));
                true
            }
        }
    }

    /// Adds the `field`.
    ///
    /// # Safety
    /// - The tag number of the `field` must not be 0.
    /// - The tag number of the `field` must be more than that of every field added before it.
    /// - The type of the message must not have a field with the tag number.
    pub unsafe fn add_unchecked(&mut self, field: FieldRef<'_>) {
        debug_assert!(field.tag() != 0);
        debug_assert!(
            self.fields
                .last()
                .is_none_or(|(tag, _): &(u16, Vec<u8>)| *tag < field.tag())
        );

        self.fields.push((field.tag(), field.value().to_vec()));
    }
}
