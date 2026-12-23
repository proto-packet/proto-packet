use crate::rust::RustGenerator;
use crate::{FieldLayout, GenError, NameErrors, ProjectLayout, StructLayout, service_names};
use proto_packet_tree::{
    FieldNameRef, Message, MessageField, ModPath, ServiceCall, Struct, StructField, SubService,
    TypeDec, TypeNameRef, TypeTag, WithCaseName, WithConfig, WithFieldName, WithTypeName,
    WithTypeTag,
};

/// A function a field makes in Rust, with the name of the field in the schema.
type FieldFunction<'a> = (FieldNameRef<'a>, String);

impl RustGenerator {
    //! Check Member Names

    /// Checks that the members of the `type_dec` don't make the same case or function.
    ///
    /// # Note
    /// - The `type_dec` is in the schema file with the `mod_path`.
    /// - The `project_layout` tells which functions a field makes.
    /// - The cases and functions are made from the names of the members in Rust.
    /// - An error has the names of the members in the schema.
    pub(crate) fn check_member_names(
        &self,
        project_layout: &ProjectLayout,
        mod_path: &ModPath,
        type_dec: &TypeDec,
    ) -> Result<(), GenError> {
        let errors: NameErrors<'_> = NameErrors::new(Self::LANGUAGE, mod_path);
        let type_name: TypeNameRef<'_> = type_dec.type_name();
        match type_dec {
            TypeDec::Struct(structure) => {
                let functions: Vec<FieldFunction<'_>> =
                    self.struct_field_functions(project_layout, structure);
                errors.check_fields(type_name, functions)
            }
            TypeDec::Message(message) => {
                let functions: Vec<FieldFunction<'_>> =
                    self.message_field_functions(project_layout, message);
                errors.check_fields(type_name, functions)
            }
            TypeDec::Enum(enumeration) => {
                self.check_case_names(errors, type_name, enumeration.cases(), false)
            }
            TypeDec::Variant(variant) => {
                self.check_case_names(errors, type_name, variant.cases(), true)
            }
            TypeDec::Service(service) => errors.check_calls(
                type_name,
                service_names(
                    service,
                    |call: &ServiceCall| self.call_ident(call),
                    |sub_service: &SubService| self.call_ident(sub_service),
                ),
            ),
        }
    }
}

impl RustGenerator {
    //! Fields

    /// Gets the functions the fields of the `structure` make.
    ///
    /// # Note
    /// - A buf clears an optional field in the tail that it sets from any source.
    fn struct_field_functions<'a>(
        &self,
        project_layout: &ProjectLayout,
        structure: &'a Struct,
    ) -> Vec<FieldFunction<'a>> {
        let struct_layout: StructLayout = StructLayout::new(project_layout, structure);
        structure
            .fields()
            .iter()
            .zip(struct_layout.fields())
            .flat_map(|(field, layout): (&StructField, &FieldLayout)| {
                let type_tag: &TypeTag = field.base_type_tag();
                let is_cleared: bool = field.is_optional()
                    && matches!(layout, FieldLayout::Tail { .. })
                    && self.is_source_type(project_layout, type_tag);
                self.field_functions(field, type_tag, is_cleared)
            })
            .collect()
    }

    /// Gets the functions the fields of the `message` make.
    ///
    /// # Note
    /// - A buf clears a field that it sets from any source.
    fn message_field_functions<'a>(
        &self,
        project_layout: &ProjectLayout,
        message: &'a Message,
    ) -> Vec<FieldFunction<'a>> {
        message
            .fields()
            .iter()
            .flat_map(|field: &MessageField| {
                let type_tag: &TypeTag = field.type_tag();
                let is_cleared: bool = self.is_source_type(project_layout, type_tag);
                self.field_functions(field, type_tag, is_cleared)
            })
            .collect()
    }

    /// Checks if a buf sets a value of the `type_tag` from any source of it.
    ///
    /// # Note
    /// - This matches [Self::is_source_setter], for a type tag in place of a field.
    fn is_source_type(&self, project_layout: &ProjectLayout, type_tag: &TypeTag) -> bool {
        match type_tag {
            TypeTag::Named(_) => !project_layout.is_enum(type_tag),
            TypeTag::List { .. } | TypeTag::Set { .. } | TypeTag::Map { .. } => true,
            TypeTag::General(_)
            | TypeTag::Integer(_)
            | TypeTag::Float(_)
            | TypeTag::Fixed(_)
            | TypeTag::Probability(_)
            | TypeTag::Time(_)
            | TypeTag::Array { .. }
            | TypeTag::Option { .. } => false,
        }
    }

    /// Gets the functions the `field` makes.
    ///
    /// # Note
    /// - The functions are its getter, its setter, its builder setter and its element setters.
    /// - The element setters are made from the `type_tag`.
    /// - With `is_cleared`, a buf has a function that clears the field.
    fn field_functions<'a, F>(
        &self,
        field: &'a F,
        type_tag: &TypeTag,
        is_cleared: bool,
    ) -> Vec<FieldFunction<'a>>
    where
        F: WithConfig + WithFieldName,
    {
        let rust_name: &str = Self::LANGUAGE.field_name(field);
        let mut functions: Vec<String> = vec![
            self.field_getter_ident(rust_name),
            self.field_setter_ident(rust_name),
            self.field_builder_ident(rust_name),
        ];
        if is_cleared {
            functions.push(self.field_clear_ident(rust_name));
        }
        functions.extend(self.element_setter_idents(rust_name, type_tag));
        functions
            .into_iter()
            .map(|function: String| (field.field_name(), function))
            .collect()
    }
}

impl RustGenerator {
    //! Cases

    /// Checks the `cases` of the enum or the variant with the `type_name`.
    ///
    /// # Note
    /// - No case can be named like the case of unrecognized tag numbers.
    /// - No two cases can make the same case in Rust.
    /// - With `has_setters`, no two cases can make the same setter of a buf.
    /// - Two cases can make the same setter. (ex: `FooBar` and `Foo_Bar` make `set_foo_bar`)
    fn check_case_names<C>(
        &self,
        errors: NameErrors<'_>,
        type_name: TypeNameRef<'_>,
        cases: &[C],
        has_setters: bool,
    ) -> Result<(), GenError>
    where
        C: WithCaseName + WithConfig,
    {
        let is_unrecognized = |case: &&C| Self::LANGUAGE.case_name(*case) == Self::UNRECOGNIZED;
        if let Some(case) = cases.iter().find(is_unrecognized) {
            return Err(errors.reserved_case(type_name, case.case_name()));
        }
        errors.check_cases(
            type_name,
            cases
                .iter()
                .map(|case: &C| (case.case_name(), self.ident(Self::LANGUAGE.case_name(case)))),
        )?;
        if has_setters {
            errors.check_cases(
                type_name,
                cases.iter().map(|case: &C| {
                    let setter: String = self.case_setter_ident(Self::LANGUAGE.case_name(case));
                    (case.case_name(), setter)
                }),
            )?;
        }
        Ok(())
    }
}
