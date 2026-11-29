use crate::{FieldLayout, FieldPresence, ProjectLayout, TypeLayout};
use proto_packet_tree::{Struct, StructField, TypeTag, WithTypeTag};

/// The layout of a struct.
#[must_use]
#[derive(Clone, Eq, PartialEq, Hash, Debug)]
pub struct StructLayout {
    fields: Vec<FieldLayout>,
    presences: Vec<FieldPresence>,
    size: usize,
    bit_count: usize,
    tail_count: usize,
    ends_offset: usize,
}

impl StructLayout {
    //! Constants

    /// The size of an end of the end table.
    pub const END_SIZE: usize = 4;

    /// The most bytes a struct can have, which its header alone can't pass.
    pub const MAX_SIZE: usize = u32::MAX as usize;
}

impl StructLayout {
    //! Construction

    /// Creates the layout of the `structure` in the project with the `project_layout`.
    ///
    /// # Note
    /// - An optional field is laid out as its base type.
    /// - The fields stored in whole bytes go first, in the declared order.
    /// - The bits are after them, in the declared order of their fields.
    /// - An optional field has a presence bit, & a `bool` field has its own bit after that.
    /// - An optional enum or variant has no presence bit.
    /// - The end list goes after the bits, with an end for each entry of the tail but the last.
    /// - The end list ends the header, & the tail starts after it.
    /// - The variable-size fields are the entries of the tail, in the declared order.
    /// - A size too large for a `usize` stays at its maximum.
    pub fn new(project_layout: &ProjectLayout, structure: &Struct) -> Self {
        let types: Vec<TypeLayout> = Self::type_layouts(project_layout, structure);
        let mut fields: Vec<(usize, FieldLayout)> = Vec::with_capacity(types.len());
        let offset: usize = Self::add_byte_fields(&types, &mut fields);
        let (presences, bit_count): (Vec<FieldPresence>, usize) =
            Self::add_bit_fields(project_layout, structure, &types, offset, &mut fields);
        let ends_offset: usize = offset.saturating_add(bit_count.div_ceil(8));
        let tail_count: usize = Self::add_tail_fields(&types, ends_offset, &mut fields);
        let ends_size: usize = Self::END_SIZE.saturating_mul(tail_count.saturating_sub(1));
        fields.sort_by_key(|(index, _): &(usize, FieldLayout)| *index);
        Self {
            fields: fields
                .into_iter()
                .map(|(_, field): (usize, FieldLayout)| field)
                .collect(),
            presences,
            size: ends_offset.saturating_add(ends_size),
            bit_count,
            tail_count,
            ends_offset,
        }
    }

    /// Gets the layout of the type of each field of the `structure`.
    fn type_layouts(project_layout: &ProjectLayout, structure: &Struct) -> Vec<TypeLayout> {
        structure
            .fields()
            .iter()
            .map(|field: &StructField| {
                TypeLayout::new(project_layout, Self::field_type(field.type_tag()).0)
            })
            .collect()
    }

    /// Adds the fields stored in whole bytes to the `fields`, where the `types` are their types.
    ///
    /// # Note
    /// - Returns the offset after the last of them.
    fn add_byte_fields(types: &[TypeLayout], fields: &mut Vec<(usize, FieldLayout)>) -> usize {
        let mut offset: usize = 0;
        for (index, layout) in types.iter().enumerate() {
            if let TypeLayout::Bytes { size } = *layout {
                fields.push((index, FieldLayout::Bytes { offset, size }));
                offset = offset.saturating_add(size);
            }
        }
        offset
    }

    /// Adds the fields stored as bits to the `fields`, where the bits start at the `offset`.
    ///
    /// # Note
    /// - Returns how each field of the `structure` tells that it is present, & the bit count.
    fn add_bit_fields(
        project_layout: &ProjectLayout,
        structure: &Struct,
        types: &[TypeLayout],
        offset: usize,
        fields: &mut Vec<(usize, FieldLayout)>,
    ) -> (Vec<FieldPresence>, usize) {
        let mut bit_count: usize = 0;
        let mut presences: Vec<FieldPresence> = Vec::with_capacity(types.len());
        for (index, (layout, field)) in types.iter().zip(structure.fields()).enumerate() {
            let presence: FieldPresence = Self::presence(project_layout, field, offset, bit_count);
            if matches!(presence, FieldPresence::Bit { .. }) {
                bit_count += 1;
            }
            presences.push(presence);
            if *layout == TypeLayout::Bit {
                let (offset, bit): (usize, u8) = Self::bit(offset, bit_count);
                fields.push((index, FieldLayout::Bit { offset, bit }));
                bit_count += 1;
            }
        }
        (presences, bit_count)
    }

    /// Adds the variable-size fields to the `fields`, where the end list is at the `ends_offset`.
    ///
    /// # Note
    /// - Returns the number of entries of the tail.
    fn add_tail_fields(
        types: &[TypeLayout],
        ends_offset: usize,
        fields: &mut Vec<(usize, FieldLayout)>,
    ) -> usize {
        let tail_count: usize = types
            .iter()
            .filter(|layout: &&TypeLayout| **layout == TypeLayout::Tail)
            .count();
        let mut tail_index: usize = 0;
        for (index, layout) in types.iter().enumerate() {
            if *layout == TypeLayout::Tail {
                let count: usize = tail_count.saturating_sub(1);
                let field: FieldLayout = FieldLayout::Tail {
                    ends: ends_offset,
                    count,
                    index: tail_index,
                };
                fields.push((index, field));
                tail_index += 1;
            }
        }
        tail_count
    }
}

impl StructLayout {
    //! Optional Fields

    /// Gets the base type of a field of the `type_tag`, & if the field is optional.
    ///
    /// # Note
    /// - Only the outer `option` makes the field optional.
    /// - An `option<option<u8>>` field is an optional field of an `option<u8>`.
    pub fn field_type(type_tag: &TypeTag) -> (&TypeTag, bool) {
        match type_tag {
            TypeTag::Option { base } => (base, true),
            _ => (type_tag, false),
        }
    }

    /// Gets how the `field` tells that it is present, in the project with the `project_layout`.
    ///
    /// # Note
    /// - The bits start at the `offset`, & the next bit is at the `index`.
    /// - An optional enum has no presence bit, since an absent enum is zeros.
    /// - An optional variant has no presence bit, since an absent variant is an empty entry.
    /// - Every other optional field has a presence bit.
    fn presence(
        project_layout: &ProjectLayout,
        field: &StructField,
        offset: usize,
        index: usize,
    ) -> FieldPresence {
        let (base, is_optional): (&TypeTag, bool) = Self::field_type(field.type_tag());
        if !is_optional {
            FieldPresence::Required
        } else if project_layout.is_enum(base) {
            FieldPresence::Zero
        } else if project_layout.is_variant(base) {
            FieldPresence::Empty
        } else {
            let (offset, bit): (usize, u8) = Self::bit(offset, index);
            FieldPresence::Bit { offset, bit }
        }
    }
}

impl StructLayout {
    //! Bits

    /// Gets the offset of the byte & the bit in it of the bit at the `index` after the `offset`.
    const fn bit(offset: usize, index: usize) -> (usize, u8) {
        (offset.saturating_add(index / 8), (index % 8) as u8)
    }
}

impl StructLayout {
    //! Properties

    /// Gets the layout of each field.
    pub fn fields(&self) -> &[FieldLayout] {
        self.fields.as_slice()
    }

    /// Gets how each field tells that it is present.
    pub fn presences(&self) -> &[FieldPresence] {
        self.presences.as_slice()
    }

    /// Gets the size of the header, in bytes.
    ///
    /// # Note
    /// - A struct without a tail is exactly this size.
    pub fn size(&self) -> usize {
        self.size
    }

    /// Gets the number of bits the struct uses.
    pub fn bit_count(&self) -> usize {
        self.bit_count
    }

    /// Gets the offset of the first byte of the bits, which are right before the end list.
    pub fn bits_offset(&self) -> usize {
        self.ends_offset - self.bit_count.div_ceil(8)
    }

    /// Gets the number of entries of the tail.
    pub fn tail_count(&self) -> usize {
        self.tail_count
    }

    /// Gets the offset of the end list.
    pub fn ends_offset(&self) -> usize {
        self.ends_offset
    }

    /// Gets the number of ends in the end list, which is one less than the number of entries.
    pub fn ends_count(&self) -> usize {
        self.tail_count.saturating_sub(1)
    }

    /// Checks if the struct has no tail.
    pub fn is_fixed_size(&self) -> bool {
        self.tail_count == 0
    }
}
