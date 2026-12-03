use crate::rust::{Form, PlainStruct, StructBit, StructFieldContext, TypeDecContext};
use crate::{FieldLayout, FieldPresence, StructLayout, TypeLevels};

/// What the generator knows about a struct.
#[must_use]
#[derive(Clone, Debug)]
pub(crate) struct StructContext {
    name: String,
    rust_name: String,
    schema: String,
    fields: Vec<StructFieldContext>,
    layout: StructLayout,
    levels: TypeLevels,
    is_builder_borrowed: bool,
    is_deprecated: bool,
    is_copy: bool,
    plain: Option<PlainStruct>,
}

impl StructContext {
    //! Construction

    /// Creates the [StructContext].
    pub(crate) const fn new(
        name: String,
        rust_name: String,
        schema: String,
        fields: Vec<StructFieldContext>,
        layout: StructLayout,
        levels: TypeLevels,
    ) -> Self {
        Self {
            name,
            rust_name,
            schema,
            fields,
            layout,
            levels,
            is_builder_borrowed: false,
            is_deprecated: false,
            is_copy: false,
            plain: None,
        }
    }

    /// Sets if the native struct is `Copy`. Returns the context itself.
    pub(crate) const fn with_copy(mut self, is_copy: bool) -> Self {
        self.is_copy = is_copy;
        self
    }

    /// Sets the plain struct. Returns the context itself.
    pub(crate) const fn with_plain(mut self, plain: Option<PlainStruct>) -> Self {
        self.plain = plain;
        self
    }

    /// Sets if the builder borrows data. Returns the context itself.
    pub(crate) const fn with_builder_borrowed(mut self, is_builder_borrowed: bool) -> Self {
        self.is_builder_borrowed = is_builder_borrowed;
        self
    }

    /// Sets if the type `is_deprecated`. Returns the context itself.
    pub(crate) const fn with_deprecated(mut self, is_deprecated: bool) -> Self {
        self.is_deprecated = is_deprecated;
        self
    }
}

impl StructContext {
    //! Properties

    /// Gets the declaration of the struct in the schema.
    pub(crate) fn schema(&self) -> &str {
        self.schema.as_str()
    }

    /// Checks if the native struct is `Copy`.
    pub(crate) fn is_copy(&self) -> bool {
        self.is_copy
    }

    /// Gets the layout.
    pub(crate) fn layout(&self) -> &StructLayout {
        &self.layout
    }

    /// Gets the plain struct, if the value of the struct in memory is its encoded bytes.
    pub(crate) fn plain(&self) -> Option<PlainStruct> {
        self.plain
    }
}

impl StructContext {
    //! Stored Order

    /// Gets the fields stored in the header, in the declared order.
    pub(crate) fn header_fields(&self) -> impl Iterator<Item = &StructFieldContext> {
        self.fields.iter().filter(|field: &&StructFieldContext| {
            !matches!(field.layout(), FieldLayout::Tail { .. })
        })
    }

    /// Checks if a field is stored in the header.
    pub(crate) fn has_header_fields(&self) -> bool {
        self.header_fields().next().is_some()
    }

    /// Gets the fields stored in the tail, in the order they are stored.
    pub(crate) fn tail_fields(&self) -> impl Iterator<Item = &StructFieldContext> {
        self.fields.iter().filter(|field: &&StructFieldContext| {
            matches!(field.layout(), FieldLayout::Tail { .. })
        })
    }

    /// Gets the fields stored in whole bytes.
    ///
    /// # Note
    /// - The fields are stored in the declared order.
    pub(crate) fn byte_fields(&self) -> impl Iterator<Item = &StructFieldContext> {
        self.fields.iter().filter(|field: &&StructFieldContext| {
            matches!(field.layout(), FieldLayout::Bytes { .. })
        })
    }

    /// Gets the bits in each byte of the bits, with their bit numbers.
    ///
    /// # Note
    /// - An optional field can have a presence bit, & a `bool` field has a value bit.
    pub(crate) fn bits(&self) -> Vec<Vec<(u8, StructBit<'_>)>> {
        let count: usize = self.layout.bit_count().div_ceil(8);
        let mut bytes: Vec<Vec<(u8, StructBit<'_>)>> = vec![Vec::default(); count];
        for field in &self.fields {
            if let FieldPresence::Bit { offset, bit } = field.presence() {
                bytes[offset - self.layout.bits_offset()].push((bit, StructBit::Presence(field)));
            }
            if let FieldLayout::Bit { offset, bit } = field.layout() {
                bytes[offset - self.layout.bits_offset()].push((bit, StructBit::Value(field)));
            }
        }
        bytes
    }
}

impl TypeDecContext for StructContext {
    type Field = StructFieldContext;

    fn name(&self) -> &str {
        self.name.as_str()
    }

    fn rust_name(&self) -> &str {
        self.rust_name.as_str()
    }

    fn noun(&self) -> &'static str {
        "struct"
    }

    fn forms(&self) -> &'static [Form] {
        &Form::STRUCT
    }

    fn fixed_size(&self) -> Option<usize> {
        self.layout.is_fixed_size().then_some(self.layout.size())
    }

    fn levels(&self) -> TypeLevels {
        self.levels
    }

    fn fields(&self) -> &[StructFieldContext] {
        self.fields.as_slice()
    }

    fn is_builder_borrowed(&self) -> bool {
        self.is_builder_borrowed
    }

    fn is_deprecated(&self) -> bool {
        self.is_deprecated
    }
}
