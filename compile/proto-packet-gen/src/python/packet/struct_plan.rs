use crate::python::{ModuleContext, ModuleSections, Packed, PyExpr, PythonGenerator};
use crate::{FieldLayout, FieldPresence, StructLayout, TypeLevels};
use proto_packet_tree::{GeneralType, Struct, StructField, TypeTag};

/// The plan of the generated code of a struct.
#[derive(Debug)]
pub(crate) struct StructPlan<'a> {
    /// The class name.
    pub(crate) class: String,

    /// The layout.
    pub(crate) layout: StructLayout,

    /// The levels.
    pub(crate) levels: TypeLevels,

    /// The fields, in the declared order.
    pub(crate) fields: Vec<FieldPlan<'a>>,

    /// The runs of the header that a `struct.Struct` packs, by the offset they start at.
    pub(crate) segments: Vec<Segment>,
}

/// The plan of a field of a struct.
#[derive(Debug)]
pub(crate) struct FieldPlan<'a> {
    /// The field.
    pub(crate) field: &'a StructField,

    /// The name of the attribute.
    pub(crate) attr: String,

    /// The type of a value, without the outer `option` of an optional field.
    pub(crate) base: &'a TypeTag,

    /// The layout.
    pub(crate) layout: FieldLayout,

    /// How the field tells that it is present.
    pub(crate) presence: FieldPresence,

    /// The code of the codec of a value, which is never split. (ex: `pps.U8` or `_Point__tags`)
    pub(crate) codec: String,

    /// How a value is packed, for a field in whole bytes that a `struct.Struct` packs.
    pub(crate) packed: Option<Packed>,

    /// If a value is a level below the struct. (see [PythonGenerator::is_nested])
    pub(crate) is_nested: bool,
}

/// A run of the header of a struct that a `struct.Struct` packs.
#[derive(Debug)]
pub(crate) struct Segment {
    /// The offset of the first byte.
    pub(crate) offset: usize,

    /// The values, in the order of their bytes.
    pub(crate) items: Vec<SegmentItem>,
}

/// A value of a segment.
#[derive(Copy, Clone, Debug)]
pub(crate) enum SegmentItem {
    /// The field with the index.
    Field(usize),

    /// The bits of the struct, in the number of bytes.
    Bits(usize),

    /// The end list, with the number of ends.
    Ends(usize),
}

impl FieldPlan<'_> {
    //! Properties

    /// Gets the name of the local variable of the field. (ex: `name_`)
    pub(crate) fn local(&self) -> String {
        format!("{}_", self.attr)
    }

    /// Checks if a present value is in a `pp.Some`, since its base type is optional too.
    #[must_use]
    pub(crate) fn is_some(&self) -> bool {
        matches!(self.base, TypeTag::Option { .. })
    }

    /// Checks if a value is a string, which is written as its UTF-8 bytes.
    #[must_use]
    pub(crate) fn is_string(&self) -> bool {
        matches!(self.base, TypeTag::General(GeneralType::String))
    }
}

impl SegmentItem {
    //! Properties

    /// Gets the format code of the item.
    pub(crate) fn code(self, plan: &StructPlan<'_>) -> String {
        match self {
            Self::Field(index) => {
                let packed: Option<&Packed> = plan.fields[index].packed.as_ref();
                packed.expect("a field of a segment is packed").code.clone()
            }
            Self::Bits(1) => "B".to_string(),
            Self::Bits(2) => "H".to_string(),
            Self::Bits(4) => "I".to_string(),
            Self::Bits(8) => "Q".to_string(),
            Self::Bits(size) => format!("{size}s"),
            Self::Ends(count) => "I".repeat(count),
        }
    }
}

impl StructPlan<'_> {
    //! Properties

    /// Gets the name of the constant of the `struct.Struct` of the segment with the `index`.
    pub(crate) fn segment_name(&self, index: usize) -> String {
        format!("_{}__S{index}", self.class)
    }

    /// Gets the name of the constant of the `struct.Struct` of the end list.
    pub(crate) fn ends_name(&self) -> String {
        format!("_{}__E", self.class)
    }

    /// Checks if the bits are unpacked as bytes, since no integer has their size.
    #[must_use]
    pub(crate) fn has_bits_bytes(&self) -> bool {
        !matches!(self.layout.bits_size(), 0 | 1 | 2 | 4 | 8)
    }

    /// Gets the mask of the bit at the `offset` and the `bit` of the byte, in the bits.
    #[must_use]
    pub(crate) fn mask(&self, offset: usize, bit: u8) -> u128 {
        1u128 << ((offset - self.layout.bits_offset()) * 8 + usize::from(bit))
    }

    /// Gets the code of the offset from the start of the struct. (ex: `s + 4`)
    pub(crate) fn at(&self, offset: usize) -> String {
        if offset == 0 {
            "s".to_string()
        } else {
            format!("s + {offset}")
        }
    }

    /// Gets the code of the start and the end of the entry of the tail with the `index`.
    pub(crate) fn entry(&self, index: usize) -> (String, String) {
        if self.layout.ends_count() == 0 {
            (self.at(self.layout.ends_offset()), "e".to_string())
        } else {
            (format!("p[{index}]"), format!("p[{}]", index + 1))
        }
    }
}

impl PythonGenerator {
    //! Struct Plan

    /// Gets the plan of the `structure`.
    ///
    /// # Note
    /// - The codec of a field is a constant when it is created by a call, so it is never split.
    pub(crate) fn struct_plan<'a>(
        &self,
        context: &ModuleContext<'_>,
        sections: &mut ModuleSections,
        structure: &'a Struct,
    ) -> StructPlan<'a> {
        let class: String = self.class_name(structure);
        let layout: StructLayout = StructLayout::new(context.layout(), structure);
        let levels: TypeLevels = context.type_dec_levels(structure);
        let fields: Vec<FieldPlan<'a>> = structure
            .fields()
            .iter()
            .zip(layout.fields().iter().zip(layout.presences()))
            .map(|(field, (field_layout, presence))| {
                let attr: String = self.field_attr(field, false);
                let base: &TypeTag = field.base_type_tag();
                let codec: String = self.field_codec(
                    context,
                    sections,
                    class.as_str(),
                    attr.as_str(),
                    base,
                    levels.is_counted(),
                );
                let packed: Option<Packed> = match field_layout {
                    FieldLayout::Bytes { .. } => self.packed(context, base, codec.as_str()),
                    FieldLayout::Bit { .. } | FieldLayout::Tail { .. } => None,
                };
                FieldPlan {
                    field,
                    attr,
                    base,
                    layout: *field_layout,
                    presence: *presence,
                    codec,
                    packed,
                    is_nested: self.is_nested(context, levels, base),
                }
            })
            .collect();
        let mut plan: StructPlan<'a> = StructPlan {
            class,
            layout,
            levels,
            fields,
            segments: Vec::default(),
        };
        plan.segments = self.segments(&plan);
        plan
    }

    /// Gets the code of the codec of a field of the type with the `class` and the field's `attr`.
    ///
    /// # Note
    /// - The field is in a type that counts its levels when `counted`.
    /// - A codec created by a call is added to the constants of the `sections`, by a name.
    pub(crate) fn field_codec(
        &self,
        context: &ModuleContext<'_>,
        sections: &mut ModuleSections,
        class: &str,
        attr: &str,
        type_tag: &TypeTag,
        counted: bool,
    ) -> String {
        let codec: PyExpr = self.codec(context, type_tag, counted);
        if codec.is_atom() {
            codec.flat()
        } else {
            let name: String = format!("_{class}__{attr}");
            sections.constants.push((name.clone(), codec));
            name
        }
    }

    /// Gets the segments of the header of the struct of the `plan`.
    ///
    /// # Note
    /// - A segment is a run of packed fields, and a field that isn't packed ends it.
    /// - The bits and the end list are after the last field in whole bytes.
    fn segments(&self, plan: &StructPlan<'_>) -> Vec<Segment> {
        let mut segments: Vec<Segment> = Vec::default();
        let mut current: Option<Segment> = None;
        for (index, field) in plan.fields.iter().enumerate() {
            let FieldLayout::Bytes { offset, .. } = field.layout else {
                continue;
            };
            if field.packed.is_some() {
                let segment: &mut Segment = current.get_or_insert_with(|| Segment {
                    offset,
                    items: Vec::default(),
                });
                segment.items.push(SegmentItem::Field(index));
            } else if let Some(segment) = current.take() {
                segments.push(segment);
            }
        }
        let mut items: Vec<SegmentItem> = Vec::default();
        if plan.layout.bits_size() > 0 {
            items.push(SegmentItem::Bits(plan.layout.bits_size()));
        }
        if plan.layout.ends_count() > 0 {
            items.push(SegmentItem::Ends(plan.layout.ends_count()));
        }
        if !items.is_empty() {
            let segment: &mut Segment = current.get_or_insert_with(|| Segment {
                offset: plan.layout.bits_offset(),
                items: Vec::default(),
            });
            segment.items.extend(items);
        }
        segments.extend(current);
        segments
    }
}
