use crate::rust::RustGenerator;
use crate::{FieldLayout, GenError, ProjectLayout, StructLayout};
use proto_packet_tree::{
    CallNameRef, CaseNameRef, FieldNameRef, Message, MessageField, ModPath, Service, Struct,
    StructField, TypeDec, TypeNameRef, TypeTag, WithCallName, WithCaseName, WithConfig,
    WithFieldName, WithTypeName, WithTypeTag,
};
use std::collections::BTreeMap;

/// The name of a field in the schema, with the functions it makes in Rust.
type FieldFunctions<'a> = (FieldNameRef<'a>, Vec<String>);

/// The name of a case in the schema & in Rust.
type CaseNames<'a> = (CaseNameRef<'a>, &'a str);

impl RustGenerator {
    //! Check Member Names

    /// Checks that the members of the `type_dec` don't make the same case or function.
    ///
    /// # Note
    /// - The `type_dec` is in the schema file with the `mod_path`.
    /// - The `project_layout` tells which functions a field makes.
    /// - The cases & functions are made from the names of the members in Rust.
    /// - An error has the names of the members in the schema.
    pub(crate) fn check_member_names(
        &self,
        project_layout: &ProjectLayout,
        mod_path: &ModPath,
        type_dec: &TypeDec,
    ) -> Result<(), GenError> {
        let type_name: TypeNameRef<'_> = type_dec.type_name();
        match type_dec {
            TypeDec::Struct(structure) => {
                let fields: Vec<FieldFunctions<'_>> =
                    self.struct_field_functions(project_layout, structure);
                self.check_field_names(mod_path, type_name, &fields)
            }
            TypeDec::Message(message) => {
                let fields: Vec<FieldFunctions<'_>> =
                    self.message_field_functions(project_layout, message);
                self.check_field_names(mod_path, type_name, &fields)
            }
            TypeDec::Enum(enumeration) => {
                let cases: Vec<CaseNames<'_>> = self.case_names(enumeration.cases());
                self.check_case_names(mod_path, type_name, &cases, false)
            }
            TypeDec::Variant(variant) => {
                let cases: Vec<CaseNames<'_>> = self.case_names(variant.cases());
                self.check_case_names(mod_path, type_name, &cases, true)
            }
            TypeDec::Service(service) => self.check_call_names(mod_path, type_name, service),
        }
    }
}

impl RustGenerator {
    //! Fields

    /// Gets the functions each field of the `structure` makes.
    ///
    /// # Note
    /// - A buf clears an optional field in the tail that it sets from any source.
    fn struct_field_functions<'a>(
        &self,
        project_layout: &ProjectLayout,
        structure: &'a Struct,
    ) -> Vec<FieldFunctions<'a>> {
        let struct_layout: StructLayout = StructLayout::new(project_layout, structure);
        structure
            .fields()
            .iter()
            .zip(struct_layout.fields())
            .map(|(field, layout): (&StructField, &FieldLayout)| {
                let type_tag: &TypeTag = field.base_type_tag();
                let is_cleared: bool = field.is_optional()
                    && matches!(layout, FieldLayout::Tail { .. })
                    && self.is_source_type(project_layout, type_tag);
                self.field_functions(field, type_tag, is_cleared)
            })
            .collect()
    }

    /// Gets the functions each field of the `message` makes.
    ///
    /// # Note
    /// - A buf clears a field that it sets from any source.
    fn message_field_functions<'a>(
        &self,
        project_layout: &ProjectLayout,
        message: &'a Message,
    ) -> Vec<FieldFunctions<'a>> {
        message
            .fields()
            .iter()
            .map(|field: &MessageField| {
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
            | TypeTag::Time(_)
            | TypeTag::Array { .. }
            | TypeTag::Option { .. } => false,
        }
    }

    /// Gets the name of the `field` in the schema, with the functions it makes.
    ///
    /// # Note
    /// - The functions are its getter, its setter, its builder setter & its element setters.
    /// - The element setters are made from the `type_tag`.
    /// - With `is_cleared`, a buf has a function that clears the field.
    fn field_functions<'a, F>(
        &self,
        field: &'a F,
        type_tag: &TypeTag,
        is_cleared: bool,
    ) -> FieldFunctions<'a>
    where
        F: WithConfig + WithFieldName,
    {
        let field_name: FieldNameRef<'a> = field.field_name();
        let rust_name: &str = self.rust_name(field, field_name.value());
        let mut functions: Vec<String> = vec![
            self.field_getter_ident(rust_name),
            self.field_setter_ident(rust_name),
            self.field_builder_ident(rust_name),
        ];
        if is_cleared {
            functions.push(self.field_clear_ident(rust_name));
        }
        functions.extend(self.element_setter_idents(rust_name, type_tag));
        (field_name, functions)
    }

    /// Checks that the `fields` of the type with the `type_name` don't make the same function.
    ///
    /// # Note
    /// - Two fields can make the same function. (ex: `name` & `set_name` make `set_name`)
    fn check_field_names(
        &self,
        mod_path: &ModPath,
        type_name: TypeNameRef<'_>,
        fields: &[FieldFunctions<'_>],
    ) -> Result<(), GenError> {
        let mut made: BTreeMap<&str, FieldNameRef<'_>> = BTreeMap::default();
        for (field_name, functions) in fields {
            for function in functions {
                if let Some(first) = made.get(function.as_str()) {
                    return Err(GenError::FieldNameConflict {
                        language: Self::LANGUAGE,
                        mod_path: mod_path.clone(),
                        type_name: type_name.into_owned(),
                        first: first.into_owned(),
                        second: field_name.into_owned(),
                        name: function.clone(),
                    });
                }
                made.insert(function.as_str(), *field_name);
            }
        }
        Ok(())
    }
}

impl RustGenerator {
    //! Cases

    /// Gets the names of each of the `cases`.
    fn case_names<'a, C>(&self, cases: &'a [C]) -> Vec<CaseNames<'a>>
    where
        C: WithCaseName + WithConfig,
    {
        cases
            .iter()
            .map(|case: &C| {
                let case_name: CaseNameRef<'_> = case.case_name();
                (case_name, self.rust_name(case, case_name.value()))
            })
            .collect()
    }

    /// Checks the `cases` of the enum or the variant with the `type_name`.
    ///
    /// # Note
    /// - No two cases can make the same case in Rust.
    /// - With `has_setters`, no two cases can make the same setter of a buf.
    /// - Two cases can make the same setter. (ex: `FooBar` & `Foo_Bar` make `set_foo_bar`)
    fn check_case_names(
        &self,
        mod_path: &ModPath,
        type_name: TypeNameRef<'_>,
        cases: &[CaseNames<'_>],
        has_setters: bool,
    ) -> Result<(), GenError> {
        self.check_reserved_cases(mod_path, type_name, cases)?;
        self.check_case_conflicts(mod_path, type_name, cases, |name: &str| self.ident(name))?;
        if has_setters {
            self.check_case_conflicts(mod_path, type_name, cases, |name: &str| {
                self.case_setter_ident(name)
            })?;
        }
        Ok(())
    }

    /// Checks that none of the `cases` is named like the case of unrecognized tag numbers.
    fn check_reserved_cases(
        &self,
        mod_path: &ModPath,
        type_name: TypeNameRef<'_>,
        cases: &[CaseNames<'_>],
    ) -> Result<(), GenError> {
        match cases
            .iter()
            .find(|(_, name): &&CaseNames<'_>| *name == Self::UNRECOGNIZED)
        {
            Some((case_name, _)) => Err(GenError::ReservedCaseName {
                language: Self::LANGUAGE,
                mod_path: mod_path.clone(),
                type_name: type_name.into_owned(),
                case_name: case_name.into_owned(),
            }),
            None => Ok(()),
        }
    }

    /// Checks that no two of the `cases` make the same name with the `make` fn.
    fn check_case_conflicts<F>(
        &self,
        mod_path: &ModPath,
        type_name: TypeNameRef<'_>,
        cases: &[CaseNames<'_>],
        make: F,
    ) -> Result<(), GenError>
    where
        F: Fn(&str) -> String,
    {
        let mut made: BTreeMap<String, CaseNameRef<'_>> = BTreeMap::default();
        for (case_name, name) in cases {
            let name: String = make(name);
            if let Some(first) = made.get(&name) {
                return Err(GenError::CaseNameConflict {
                    language: Self::LANGUAGE,
                    mod_path: mod_path.clone(),
                    type_name: type_name.into_owned(),
                    first: first.into_owned(),
                    second: case_name.into_owned(),
                    name,
                });
            }
            made.insert(name, *case_name);
        }
        Ok(())
    }
}

impl RustGenerator {
    //! Calls

    /// Checks that no two calls of the `service` with the `type_name` make the same function.
    fn check_call_names(
        &self,
        mod_path: &ModPath,
        type_name: TypeNameRef<'_>,
        service: &Service,
    ) -> Result<(), GenError> {
        let mut made: BTreeMap<String, CallNameRef<'_>> = BTreeMap::default();
        for call in service.calls() {
            let function: String = self.call_ident(call);
            if let Some(first) = made.get(&function) {
                return Err(GenError::CallNameConflict {
                    language: Self::LANGUAGE,
                    mod_path: mod_path.clone(),
                    type_name: type_name.into_owned(),
                    first: first.into_owned(),
                    second: call.call_name().into_owned(),
                    name: function,
                });
            }
            made.insert(function, call.call_name());
        }
        Ok(())
    }
}
