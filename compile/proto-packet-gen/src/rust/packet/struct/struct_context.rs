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
            plain: None,
        }
    }

    /// Sets the plain struct, which only a plain struct has. Returns the context itself.
    pub(crate) const fn with_plain(mut self, plain: Option<PlainStruct>) -> Self {
        self.plain = plain;
        self
    }
}

impl StructContext {
    //! Properties

    /// Gets the declaration of the struct in the schema.
    pub(crate) fn schema(&self) -> &str {
        self.schema.as_str()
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
}

impl StructContext {
    //! Stored Order

    /// Gets the fields stored in the header, in the declared order.
    pub(crate) fn header_fields(&self) -> Vec<&StructFieldContext> {
        self.fields
            .iter()
            .filter(|field: &&StructFieldContext| {
                !matches!(field.layout(), FieldLayout::Tail { .. })
            })
            .collect()
    }

    /// Gets the fields stored in the tail, in the order they are stored.
    pub(crate) fn tail_fields(&self) -> Vec<&StructFieldContext> {
        self.fields
            .iter()
            .filter(|field: &&StructFieldContext| {
                matches!(field.layout(), FieldLayout::Tail { .. })
            })
            .collect()
    }

    /// Gets the fields stored in whole bytes, in the order they are stored.
    pub(crate) fn byte_fields(&self) -> Vec<&StructFieldContext> {
        let mut fields: Vec<(usize, &StructFieldContext)> = self
            .fields
            .iter()
            .filter_map(|field: &StructFieldContext| match field.layout() {
                FieldLayout::Bytes { offset, .. } => Some((offset, field)),
                FieldLayout::Bit { .. } | FieldLayout::Tail { .. } => None,
            })
            .collect();
        fields.sort_by_key(|(offset, _): &(usize, &StructFieldContext)| *offset);
        fields
            .into_iter()
            .map(|(_, field): (usize, &StructFieldContext)| field)
            .collect()
    }

    /// Gets the bits, for each byte of the bits, with the bit of each one.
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
