use crate::GenError;
use crate::rust::RustGenerator;
use proto_packet_tree::{
    CaseNameRef, FieldNameRef, MessageField, ModPath, StructField, TypeDec, TypeNameRef, TypeTag,
    WithCaseName, WithConfig, WithFieldName, WithTypeName, WithTypeTag,
};
use std::collections::BTreeMap;

/// The name of a field in the schema & in Rust, with its type tag.
type FieldNames<'a> = (FieldNameRef<'a>, &'a str, &'a TypeTag);

/// The name of a case in the schema & in Rust.
type CaseNames<'a> = (CaseNameRef<'a>, &'a str);

impl RustGenerator {
    //! Check Member Names

    /// Checks that the members of the `type_dec` don't make the same function or generated case.
    ///
    /// # Note
    /// - The `type_dec` is in the schema file with the `mod_path`.
    /// - The functions are made from the names of the members in Rust.
    /// - An error has the names of the members in the schema.
    pub(crate) fn check_member_names(
        &self,
        mod_path: &ModPath,
        type_dec: &TypeDec,
    ) -> Result<(), GenError> {
        let type_name: TypeNameRef<'_> = type_dec.type_name();
        match type_dec {
            TypeDec::Struct(structure) => {
                let fields: Vec<FieldNames<'_>> =
                    self.field_names(structure.fields(), StructField::base_type_tag);
                self.check_field_names(mod_path, type_name, &fields)
            }
            TypeDec::Message(message) => {
                let fields: Vec<FieldNames<'_>> =
                    self.field_names(message.fields(), MessageField::type_tag);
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
            TypeDec::Service(_) => Ok(()),
        }
    }

    /// Gets the names of each of the `fields`, with the type tag the `type_tag` fn gets of it.
    ///
    /// # Note
    /// - The type tag is the one the element setters of the field are made from.
    fn field_names<'a, F>(
        &self,
        fields: &'a [F],
        type_tag: fn(&F) -> &TypeTag,
    ) -> Vec<FieldNames<'a>>
    where
        F: WithConfig + WithFieldName,
    {
        fields
            .iter()
            .map(|field: &F| {
                let field_name: FieldNameRef<'_> = field.field_name();
                let rust_name: &str = self.rust_name(field, field_name.value());
                (field_name, rust_name, type_tag(field))
            })
            .collect()
    }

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

    /// Checks that the `fields` of the type with the `type_name` don't make the same function.
    ///
    /// # Note
    /// - The functions of a field are its getter, its setters & its clear function.
    /// - Two fields can make the same function. (ex: `name` & `set_name` make `set_name`)
    fn check_field_names(
        &self,
        mod_path: &ModPath,
        type_name: TypeNameRef<'_>,
        fields: &[FieldNames<'_>],
    ) -> Result<(), GenError> {
        let mut functions: BTreeMap<String, FieldNameRef<'_>> = BTreeMap::default();
        for (field_name, name, type_tag) in fields {
            let mut generated: Vec<String> = vec![
                self.field_getter_ident(name),
                self.field_setter_ident(name),
                self.field_clear_ident(name),
                self.field_builder_ident(name),
            ];
            generated.extend(self.element_setter_idents(name, type_tag));
            for function in generated {
                if let Some(first) = functions.get(&function) {
                    return Err(GenError::FieldNameConflict {
                        language: Self::LANGUAGE,
                        mod_path: mod_path.clone(),
                        type_name: type_name.into_owned(),
                        first: first.into_owned(),
                        second: field_name.into_owned(),
                        name: function,
                    });
                }
                functions.insert(function, *field_name);
            }
        }
        Ok(())
    }

    /// Checks the `cases` of the enum or the variant with the `type_name`.
    ///
    /// # Note
    /// - No case can be named like the case of unrecognized tag numbers.
    /// - With `has_functions`, two cases can't make the same function of a case.
    /// - Two cases can make the same function. (ex: `FooBar` & `Foo_Bar` make `set_foo_bar`)
    /// - Every case of a variant has a setter in the buf, so the setters are checked.
    fn check_case_names(
        &self,
        mod_path: &ModPath,
        type_name: TypeNameRef<'_>,
        cases: &[CaseNames<'_>],
        has_functions: bool,
    ) -> Result<(), GenError> {
        let mut setters: BTreeMap<String, CaseNameRef<'_>> = BTreeMap::default();
        for (case_name, name) in cases {
            if *name == Self::UNRECOGNIZED {
                return Err(GenError::ReservedCaseName {
                    language: Self::LANGUAGE,
                    mod_path: mod_path.clone(),
                    type_name: type_name.into_owned(),
                    case_name: case_name.into_owned(),
                });
            }
            if !has_functions {
                continue;
            }
            let setter: String = self.case_setter_ident(name);
            if let Some(first) = setters.get(&setter) {
                return Err(GenError::CaseNameConflict {
                    language: Self::LANGUAGE,
                    mod_path: mod_path.clone(),
                    type_name: type_name.into_owned(),
                    first: first.into_owned(),
                    second: case_name.into_owned(),
                    name: setter,
                });
            }
            setters.insert(setter, *case_name);
        }
        Ok(())
    }
}
