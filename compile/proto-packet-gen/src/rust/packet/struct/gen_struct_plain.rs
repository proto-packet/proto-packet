use crate::rust::{PlainCheck, PlainStruct, RustGenerator, StructContext, TypeDecContext};
use crate::{ProjectLayout, StructLayout, StructOrder, TypeLayout};
use code_gen::WithStatements;
use code_gen::rust::{Function, Signature, Var, WithResult, WithUnsafeFlag, WithVarParams};
use proto_packet_tree::{
    FloatType, GeneralType, LinkedProject, QualifiedName, Struct, TimeType, TypeTag, WithTypeTag,
};
use std::collections::BTreeMap;

impl RustGenerator {
    //! Plain Structs

    /// Gets the plain structs of the linked `project` with the `layout`.
    ///
    /// # Note
    /// - Each struct is checked once, after the structs it holds.
    /// - A struct in a loop holds a struct that isn't checked yet, so it isn't plain.
    /// - A loop has a boxed field, & a boxed field isn't plain.
    pub(crate) fn plain_structs(
        &self,
        project: &LinkedProject,
        layout: &ProjectLayout,
    ) -> BTreeMap<QualifiedName, PlainStruct> {
        let mut plain_structs: BTreeMap<QualifiedName, PlainStruct> = BTreeMap::default();
        for (name, structure) in StructOrder::new(project).structs() {
            if let Some(plain) = self.plain_struct(layout, &plain_structs, structure) {
                plain_structs.insert(name.clone(), plain);
            }
        }
        plain_structs
    }

    /// Gets the [PlainStruct] of the `structure`, if it is plain.
    ///
    /// # Note
    /// - The `plain_structs` are the plain structs the `structure` can hold.
    /// - A struct with a tail or with bits isn't plain, & neither is a struct of no size.
    /// - A `repr(C)` struct has its fields in the declared order, like the header.
    /// - The encoding of a struct has no padding.
    /// - A field must start at a multiple of its alignment, or the native struct has padding.
    /// - A struct must end at a multiple of its alignment, or the native struct has padding.
    fn plain_struct(
        &self,
        layout: &ProjectLayout,
        plain_structs: &BTreeMap<QualifiedName, PlainStruct>,
        structure: &Struct,
    ) -> Option<PlainStruct> {
        let struct_layout: StructLayout = StructLayout::new(layout, structure);
        if !struct_layout.is_fixed_size() || struct_layout.bit_count() > 0 {
            return None;
        }
        let mut offset: usize = 0;
        let mut align: usize = 1;
        let mut check: Option<PlainCheck> = None;
        for field in structure.fields() {
            if field.is_boxed() {
                return None;
            }
            let (size, field_align, field_check): (usize, usize, PlainCheck) =
                self.plain_type(layout, plain_structs, field.type_tag())?;
            if !offset.is_multiple_of(field_align) {
                return None;
            }
            offset = offset.checked_add(size)?;
            align = align.max(field_align);
            check = Some(check.map_or(field_check, |check: PlainCheck| check.merge(field_check)));
        }
        if offset == 0 || !offset.is_multiple_of(align) {
            return None;
        }
        Some(PlainStruct::new(align, check.unwrap_or(PlainCheck::None)))
    }

    /// Gets the size, the alignment & the check of the `type_tag` if it is plain.
    ///
    /// # Note
    /// - The alignment of a number is its size, the largest any target gives it.
    /// - A struct with no padding at the largest alignment has none at a smaller one.
    /// - A `bool` isn't plain, since it is a bit in a struct & in an array.
    fn plain_type(
        &self,
        layout: &ProjectLayout,
        plain_structs: &BTreeMap<QualifiedName, PlainStruct>,
        type_tag: &TypeTag,
    ) -> Option<(usize, usize, PlainCheck)> {
        match type_tag {
            TypeTag::General(general) => {
                let size: usize = TypeLayout::general_size(*general)?;
                match general {
                    GeneralType::Uuid => Some((size, 1, PlainCheck::None)),
                    GeneralType::Character => Some((size, size, PlainCheck::Char)),
                    GeneralType::Boolean | GeneralType::String | GeneralType::Bitset => None,
                }
            }
            TypeTag::Integer(integer) => {
                let size: usize = TypeLayout::integer_size(*integer);
                Some((size, size, PlainCheck::None))
            }
            TypeTag::Float(float) => {
                let size: usize = TypeLayout::float_size(*float);
                let check: PlainCheck = match float {
                    FloatType::Float32 => PlainCheck::Float32,
                    FloatType::Float64 => PlainCheck::Float64,
                };
                Some((size, size, check))
            }
            TypeTag::Time(time) => {
                let size: usize = TypeLayout::time_size(*time);
                let check: PlainCheck = match time {
                    TimeType::TimeOfDay => PlainCheck::TimeOfDay,
                    _ => PlainCheck::None,
                };
                Some((size, size, check))
            }
            TypeTag::Named(name) => {
                let plain: &PlainStruct = plain_structs.get(name.value())?;
                Some((
                    layout.fixed_size(name.to_ref())?,
                    plain.align(),
                    plain.check(),
                ))
            }
            TypeTag::Array { len, base } => {
                let (size, align, check): (usize, usize, PlainCheck) =
                    self.plain_type(layout, plain_structs, base)?;
                Some((size.checked_mul(len.get() as usize)?, align, check))
            }
            TypeTag::List { .. }
            | TypeTag::Set { .. }
            | TypeTag::Map { .. }
            | TypeTag::Option { .. } => None,
        }
    }
}

impl RustGenerator {
    //! Plain Struct Code

    /// Gets the statement that checks that the native struct is as large as its encoding.
    ///
    /// # Note
    /// - The check is done when the generated code is compiled.
    /// - A struct that isn't plain has no statement.
    /// - A target that pads the struct fails to compile, instead of copying the wrong bytes.
    pub(crate) fn plain_size_assertion(
        &self,
        context: &StructContext,
        type_ident: &str,
    ) -> Option<String> {
        context.plain().map(|_: PlainStruct| {
            format!(
                "const _: () = assert!(std::mem::size_of::<{type_ident}>() == {});",
                context.layout().size()
            )
        })
    }

    /// Gets the functions of the `Element` impl that check & decode many plain structs at once.
    ///
    /// # Note
    /// - Each function comes with its name.
    /// - A struct that isn't plain has none of these functions.
    /// - Structs of only one kind of checked number are checked as those numbers.
    /// - The check of a list of plain structs is one loop over the bytes of the list.
    /// - Structs of numbers that are always valid have no check.
    /// - A struct that counts its levels is checked one at a time.
    /// - The numbers of a struct don't have the levels of the struct.
    /// - The structs of a list are decoded by a copy of its bytes, & encoded by a copy of theirs.
    pub(crate) fn plain_element_functions(
        &self,
        context: &StructContext,
    ) -> Vec<(&'static str, Function)> {
        let Some(plain) = context.plain() else {
            return Vec::default();
        };
        let mut functions: Vec<(&'static str, Function)> = Vec::default();
        let check: Option<(&str, String)> = match plain.check() {
            PlainCheck::None => Some(("_bytes", "Ok(())".to_string())),
            PlainCheck::Float32 => Some((
                "bytes",
                self.plain_check(format!("{}::Float32", Self::TYPES).as_str()),
            )),
            PlainCheck::Float64 => Some((
                "bytes",
                self.plain_check(format!("{}::Float64", Self::TYPES).as_str()),
            )),
            PlainCheck::Char => Some(("bytes", self.plain_check("char"))),
            PlainCheck::TimeOfDay => Some((
                "bytes",
                self.plain_check(format!("{}::TimeOfDay", Self::TYPES).as_str()),
            )),
            PlainCheck::Mixed => None,
        };
        if let Some((bytes, expression)) = check
            && !context.levels().is_counted()
        {
            functions.push((
                "validate_elements",
                Function::from(
                    Signature::from("validate_elements")
                        .with_param(Var::from((bytes, "&[u8]")))
                        .with_result(format!("Result<(), {}>", Self::ERROR)),
                )
                .with_literal(expression),
            ));
        }
        functions.push((
            "decode_elements_unchecked",
            Function::from(
                Signature::from("decode_elements_unchecked")
                    .with_unsafe(true)
                    .with_param(Var::from(("bytes", "&[u8]")))
                    .with_result("Vec<Self>"),
            )
            .with_literal(format!(
                "unsafe {{ {}::decode_plain_elements_unchecked(bytes) }}",
                Self::SUPPORT
            )),
        ));
        functions.push((
            "encode_sources_unchecked",
            Function::from(
                Signature::from("encode_sources_unchecked")
                    .with_unsafe(true)
                    .with_param(Var::from(("sources", "&[Self]")))
                    .with_param(Var::from(("target", "&mut [u8]")))
                    .with_result("usize"),
            )
            .with_literal(format!(
                "unsafe {{ {}::encode_plain_elements_unchecked(sources, target) }}",
                Self::SUPPORT
            )),
        ));
        functions
    }

    /// Gets the expression that checks the `bytes` as back-to-back values of the `number` type.
    fn plain_check(&self, number: &str) -> String {
        format!(
            "<{number} as {}::Element>::validate_elements(bytes)",
            Self::IO
        )
    }
}
