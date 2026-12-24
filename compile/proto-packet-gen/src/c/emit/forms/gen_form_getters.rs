use super::{CInline, CSlice, CStatement};
use crate::c::{CContext, CGenerator, CMember, CType, CValue};
use crate::{FieldLayout, FieldPresence, StructLayout};

impl CGenerator {
    //! Form Getters

    /// Gets the getter of each field of the struct with the C `name` and the `layout`.
    ///
    /// # Note
    /// - A field the runtime doesn't need to read is read in place, for speed.
    pub(super) fn struct_getters(
        context: &CContext<'_>,
        name: &str,
        members: &[CMember<'_>],
        layout: &StructLayout,
    ) -> Vec<CInline> {
        members
            .iter()
            .enumerate()
            .filter_map(|(index, member): (usize, &CMember<'_>)| {
                let c_type: &CType = member.c_type.as_ref()?;
                let getter: String = format!("{name}Ref_get_{}", member.member);
                let view: String = context.view_type(c_type);
                let params: Vec<String> = vec![format!("{name}Ref ref")];
                let field: FieldLayout = layout.fields()[index];
                let presence: FieldPresence = layout.presences()[index];
                if let Some((read, zero)) = Self::field_read(context, c_type, field, presence) {
                    let presence: Option<String> = Self::field_presence(&read, presence);
                    return Some(CInline::struct_field(
                        getter, &view, params, read, presence, zero,
                    ));
                }
                if let Some(source) = Self::field_slice(layout, field)
                    && let Some((slice, present)) = Self::slice_read(context, c_type, presence)
                {
                    return Some(CInline::slice_field(
                        getter, &view, params, source, &slice, present,
                    ));
                }
                Some(CInline::view(
                    getter,
                    view.as_str(),
                    params,
                    "pp_ref_struct_field",
                    Self::args(name, &["ref.data", "ref.len", &index.to_string()]),
                ))
            })
            .collect()
    }

    /// Gets the C expression that reads the field of the `c_type` in place, and its zero.
    ///
    /// # Note
    /// - It is `None` for a field the runtime reads, which isn't a number, a `bool` or an enum.
    fn field_read(
        context: &CContext<'_>,
        c_type: &CType,
        field: FieldLayout,
        presence: FieldPresence,
    ) -> Option<(String, &'static str)> {
        let base: &CType = match (c_type, presence) {
            (CType::Option(base), FieldPresence::Bit { .. } | FieldPresence::Zero) => base,
            (c_type, FieldPresence::Required) => c_type,
            _ => return None,
        };
        let (kind, zero): (&str, &str) = CValue::in_place(context, base)?;
        match field {
            FieldLayout::Bit { offset, bit } if kind == "bool" => {
                Some((format!("pp_read_bit(ref.data, {offset}, {bit})"), zero))
            }
            FieldLayout::Bytes { offset, .. } if kind != "bool" => {
                let at: String = if offset == 0 {
                    "ref.data".to_string()
                } else {
                    format!("ref.data + {offset}")
                };
                Some((format!("pp_read_{kind}({at})"), zero))
            }
            _ => None,
        }
    }

    /// Gets how the view of a field of the `c_type` is read from its slice, with the C expression of
    /// whether an optional field is present.
    ///
    /// # Note
    /// - It is `None` for a field whose view the runtime reads.
    fn slice_read(
        context: &CContext<'_>,
        c_type: &CType,
        presence: FieldPresence,
    ) -> Option<(CSlice, Option<String>)> {
        match presence {
            FieldPresence::Required => Some((CSlice::new(context, c_type)?, None)),
            FieldPresence::Bit { offset, bit } => Some((
                CSlice::of_option(context, c_type)?,
                Some(format!(
                    "ref.data != NULL && pp_read_bit(ref.data, {offset}, {bit})"
                )),
            )),
            FieldPresence::Empty => Some((
                CSlice::of_option(context, c_type)?,
                Some("slice.len > 0".to_string()),
            )),
            FieldPresence::Zero => None,
        }
    }

    /// Gets the statement that gets the slice of the `field`, or `None` for a bit.
    fn field_slice(layout: &StructLayout, field: FieldLayout) -> Option<CStatement> {
        let (function, place): (&str, Vec<usize>) = match field {
            FieldLayout::Bit { .. } => return None,
            FieldLayout::Bytes { offset, size } => ("pp_ref_bytes", vec![offset, size]),
            FieldLayout::Tail { index, .. } => {
                let ends_offset: usize = layout.ends_offset();
                let first: usize = layout.size() - ends_offset;
                let count: usize = layout.ends_count() + 1;
                ("pp_ref_tail", vec![ends_offset, count, first, index])
            }
        };
        let mut args: Vec<String> = vec!["ref.data".to_string()];
        if matches!(field, FieldLayout::Tail { .. }) {
            args.push("ref.len".to_string());
        }
        args.extend(place.iter().map(usize::to_string));
        Some(CStatement::Call(
            format!("pp_bytes slice = {function}("),
            args,
        ))
    }

    /// Gets the C expression of whether an optional field whose value has the `read` is present.
    fn field_presence(read: &str, presence: FieldPresence) -> Option<String> {
        match presence {
            FieldPresence::Bit { offset, bit } => {
                Some(format!("pp_read_bit(ref.data, {offset}, {bit})"))
            }
            FieldPresence::Zero => Some(format!("{read} != 0")),
            FieldPresence::Required | FieldPresence::Empty => None,
        }
    }

    /// Gets the getter of each field of the message with the C `name`, and of its unknown fields.
    ///
    /// # Note
    /// - A field the runtime doesn't need to read is read in place, for speed.
    pub(super) fn message_getters(
        context: &CContext<'_>,
        name: &str,
        members: &[CMember<'_>],
    ) -> Vec<CInline> {
        let mut functions: Vec<CInline> = members
            .iter()
            .filter_map(|member: &CMember<'_>| {
                let c_type: &CType = member.c_type.as_ref()?;
                let getter: String = format!("{name}Ref_get_{}", member.member);
                let view: String = context.view_type(c_type);
                let params: Vec<String> = vec![format!("{name}Ref ref")];
                if let Some(slice) = CSlice::of_option(context, c_type) {
                    return Some(CInline::message_field(
                        getter, &view, params, member.tag, &slice,
                    ));
                }
                Some(CInline::view(
                    getter,
                    view.as_str(),
                    params,
                    "pp_ref_message_field",
                    Self::args(name, &["ref.data", "ref.len", &member.tag.to_string()]),
                ))
            })
            .collect();
        functions.push(CInline::call(
            format!("{name}Ref_unknown_fields"),
            "pp_error",
            Self::params(
                &format!("{name}Ref ref"),
                &["pp_arena *arena", "pp_unknown_fields *fields"],
            ),
            "pp_ref_unknown_fields",
            Self::args(name, &["ref.data", "ref.len", "arena", "fields"]),
        ));
        functions
    }

    /// Gets the tag and the getter of each case of the variant with the C `name`, and of an unknown
    /// one.
    ///
    /// # Note
    /// - A getter gets whether the variant is its case, and the view of the value of a case with
    ///   one.
    pub(super) fn variant_getters(
        context: &CContext<'_>,
        name: &str,
        members: &[CMember<'_>],
    ) -> Vec<CInline> {
        let form: String = format!("{name}Ref ref");
        let mut functions: Vec<CInline> = vec![CInline::call(
            format!("{name}Ref_tag"),
            "uint16_t",
            vec![form.clone()],
            "pp_ref_variant_tag",
            vec!["ref.data".to_string(), "ref.len".to_string()],
        )];
        for member in members {
            let (params, view, size): (Vec<String>, &str, &str) = match &member.c_type {
                Some(c_type) => (
                    Self::params(&form, &[&format!("{} *value", context.view_type(c_type))]),
                    "value",
                    "sizeof *value",
                ),
                None => (vec![form.clone()], "NULL", "0"),
            };
            functions.push(CInline::call(
                format!("{name}Ref_get_{}", member.member),
                "bool",
                params,
                "pp_ref_variant_case",
                Self::args(name, &["ref.data", "ref.len", &member.constant, view, size]),
            ));
        }
        functions.push(CInline::call(
            format!("{name}Ref_unknown"),
            "bool",
            Self::params(&form, &["pp_bytes *value"]),
            "pp_ref_variant_unknown",
            Self::args(name, &["ref.data", "ref.len", "value"]),
        ));
        functions
    }
}
