use crate::rust::{
    PlainCheck, PlainStruct, RustGenerator, StructContext, TypeDecContext, ValueCheck,
};
use crate::{FieldLayout, ProjectLayout, StructLayout, StructOrder, TypeLayout};
use code_gen::WithStatements;
use code_gen::rust::{
    Function, Signature, Var, WithAttributes, WithResult, WithUnsafeFlag, WithVarParams,
};
use proto_packet_tree::{GeneralType, QualifiedName, Struct, StructField, TypeTag, WithTypeTag};
use std::collections::{BTreeMap, BTreeSet};

impl RustGenerator {
    //! Plain Structs

    /// Gets the plain structs in the struct `order` of a project with the `layout`.
    ///
    /// # Note
    /// - Each struct is checked once, after the structs it holds.
    /// - A struct in a loop holds a struct that isn't checked yet, so it isn't plain.
    /// - A loop has a boxed field, and a boxed field isn't plain.
    /// - A struct of the `dependency_types` gets `PlainCheck::Mixed`, so a struct that holds it
    ///   still validates its fields through the dependency's own checks while copying its bytes.
    pub(crate) fn plain_structs(
        &self,
        order: &StructOrder<'_>,
        layout: &ProjectLayout,
        dependency_types: &BTreeSet<QualifiedName>,
    ) -> BTreeMap<QualifiedName, PlainStruct> {
        let mut plain_structs: BTreeMap<QualifiedName, PlainStruct> = BTreeMap::default();
        for (name, structure) in order.structs() {
            if let Some(plain) = self.plain_struct(layout, &plain_structs, structure) {
                let plain: PlainStruct = if dependency_types.contains(name) {
                    PlainStruct::new(plain.align(), PlainCheck::Mixed)
                } else {
                    plain
                };
                plain_structs.insert(name.clone(), plain);
            }
        }
        plain_structs
    }

    /// Gets the [PlainStruct] of the `structure`, if it is plain.
    ///
    /// # Note
    /// - The `plain_structs` are the plain structs the `structure` can hold.
    /// - A struct with a tail or with bits isn't plain, and neither is a struct of no size.
    /// - A `repr(C)` struct has its fields in the declared order, like the header.
    /// - The encoding of a struct has no padding.
    /// - A struct must end at a multiple of its alignment, or the native struct has padding.
    fn plain_struct(
        &self,
        layout: &ProjectLayout,
        plain_structs: &BTreeMap<QualifiedName, PlainStruct>,
        structure: &Struct,
    ) -> Option<PlainStruct> {
        let struct_layout: StructLayout = StructLayout::new(layout, structure);
        let size: usize = struct_layout.size();
        if !struct_layout.is_fixed_size() || struct_layout.bit_count() > 0 || size == 0 {
            return None;
        }
        let mut align: usize = 1;
        let mut check: Option<PlainCheck> = None;
        for (field, field_layout) in structure.fields().iter().zip(struct_layout.fields()) {
            let (field_align, field_check): (usize, PlainCheck) =
                self.plain_field(layout, plain_structs, field, *field_layout)?;
            align = align.max(field_align);
            check = Some(check.map_or(field_check, |check: PlainCheck| check.merge(field_check)));
        }
        size.is_multiple_of(align)
            .then(|| PlainStruct::new(align, check.unwrap_or(PlainCheck::None)))
    }

    /// Gets the alignment and the check of the `field` with the `field_layout`, if it is plain.
    ///
    /// # Note
    /// - A boxed field isn't plain.
    /// - A field must start at a multiple of its alignment, or the native struct has padding.
    fn plain_field(
        &self,
        layout: &ProjectLayout,
        plain_structs: &BTreeMap<QualifiedName, PlainStruct>,
        field: &StructField,
        field_layout: FieldLayout,
    ) -> Option<(usize, PlainCheck)> {
        let FieldLayout::Bytes { offset, .. } = field_layout else {
            return None;
        };
        if field.is_boxed() {
            return None;
        }
        let (align, check): (usize, PlainCheck) =
            self.plain_type(layout, plain_structs, field.type_tag())?;
        offset.is_multiple_of(align).then_some((align, check))
    }

    /// Gets the alignment and the check of the `type_tag` if it is plain.
    ///
    /// # Note
    /// - The alignment of a number is its size, the largest any target gives it.
    /// - A struct with no padding at the largest alignment has none at a smaller one.
    /// - A `uuid` is an array of bytes.
    /// - A `bool` isn't plain, since it is a bit in a struct and in an array.
    fn plain_type(
        &self,
        layout: &ProjectLayout,
        plain_structs: &BTreeMap<QualifiedName, PlainStruct>,
        type_tag: &TypeTag,
    ) -> Option<(usize, PlainCheck)> {
        match type_tag {
            TypeTag::Named(name) => {
                let plain: &PlainStruct = plain_structs.get(name.value())?;
                Some((plain.align(), plain.check()))
            }
            TypeTag::Array { base, .. } => self.plain_type(layout, plain_structs, base),
            TypeTag::General(GeneralType::Uuid) => Some((1, PlainCheck::None)),
            TypeTag::General(GeneralType::Character)
            | TypeTag::Integer(_)
            | TypeTag::Float(_)
            | TypeTag::Fixed(_)
            | TypeTag::Probability(_)
            | TypeTag::Time(_) => match TypeLayout::new(layout, type_tag) {
                TypeLayout::Bytes { size } => {
                    Some((size, PlainCheck::from(ValueCheck::of(type_tag))))
                }
                TypeLayout::Bit | TypeLayout::Tail => None,
            },
            TypeTag::General(
                GeneralType::Boolean
                | GeneralType::String
                | GeneralType::Bitset
                | GeneralType::BigInt,
            )
            | TypeTag::List { .. }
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

    /// Gets the functions of the `Element` impl that check and decode many plain structs at once.
    ///
    /// # Note
    /// - Each function comes with its name.
    /// - A struct that isn't plain has none of these functions.
    /// - The structs of a list are decoded by a copy of its bytes, and encoded by a copy of theirs.
    pub(crate) fn plain_element_functions(
        &self,
        context: &StructContext,
    ) -> Vec<(&'static str, Function)> {
        let Some(plain) = context.plain() else {
            return Vec::default();
        };
        let mut functions: Vec<(&'static str, Function)> = Vec::default();
        if let Some(validate) = self.plain_validate_elements(context, plain) {
            functions.push(("validate_elements", validate));
        }
        functions.push(("decode_elements_unchecked", self.plain_decode_elements()));
        functions.push(("encode_sources_unchecked", self.plain_encode_sources()));
        functions
    }

    /// Gets the function that checks back-to-back values of the `plain` struct.
    ///
    /// # Note
    /// - Structs of only one checked value type are checked as those values.
    /// - The check of a list of plain structs is then one loop over the bytes of the list.
    /// - Structs of values that are always valid have no check.
    /// - A struct that counts its levels is checked one at a time.
    /// - The values of a struct don't have the levels of the struct.
    fn plain_validate_elements(
        &self,
        context: &StructContext,
        plain: PlainStruct,
    ) -> Option<Function> {
        if context.levels().is_counted() {
            return None;
        }
        let size: usize = context.layout().size();
        let (bytes, check): (&str, String) = match plain.check() {
            PlainCheck::None if size <= 1 => ("_bytes", "Ok(())".to_string()),
            PlainCheck::None => ("bytes", "Ok(())".to_string()),
            PlainCheck::Value(check) => ("bytes", self.plain_value_check(check)),
            PlainCheck::Mixed => return None,
        };
        let signature: Signature = Signature::from("validate_elements")
            .with_param(Var::from((bytes, "&[u8]")))
            .with_result(format!("Result<(), {}>", Self::ERROR));
        let mut function: Function = Function::from(signature).with_attribute("inline");
        if size > 1 {
            function.add_literal(format!(
                "if !bytes.len().is_multiple_of({size}) {{ return Err({}::InvalidList); }}",
                Self::ERROR
            ));
        }
        Some(function.with_literal(check))
    }

    /// Gets the expression that checks the `bytes` as back-to-back values with the `check`.
    fn plain_value_check(&self, check: ValueCheck) -> String {
        format!(
            "<{} as {}::Element>::validate_elements(bytes)",
            self.value_check_type(check),
            Self::IO
        )
    }

    /// Gets the function that decodes back-to-back plain structs by a copy of their bytes.
    fn plain_decode_elements(&self) -> Function {
        let signature: Signature = Signature::from("decode_elements_unchecked")
            .with_unsafe(true)
            .with_param(Var::from(("bytes", "&[u8]")))
            .with_result("Vec<Self>");
        Function::from(signature).with_literal(format!(
            "unsafe {{ {}::decode_plain_elements_unchecked(bytes) }}",
            Self::SUPPORT
        ))
    }

    /// Gets the function that encodes plain structs back to back by a copy of their bytes.
    fn plain_encode_sources(&self) -> Function {
        let signature: Signature = Signature::from("encode_sources_unchecked")
            .with_unsafe(true)
            .with_param(Var::from(("sources", "&[Self]")))
            .with_param(Var::from(("target", "&mut [u8]")))
            .with_result("usize");
        Function::from(signature).with_literal(format!(
            "unsafe {{ {}::encode_plain_elements_unchecked(sources, target) }}",
            Self::SUPPORT
        ))
    }
}
