use crate::typescript::ScriptGenerator;
use crate::{GenError, NameErrors};
use proto_packet_tree::{
    CaseNameRef, FieldNameRef, LinkedProject, MessageField, SchemaFile, ServiceCall, StructField,
    TypeDec, TypeNameRef, TypeTag, WithCallName, WithCaseName, WithConfig, WithFieldName,
    WithTypeName, WithTypeTag,
};

impl ScriptGenerator {
    //! Check Names

    /// Checks that the names of the `project` don't make the same name in the generated code.
    ///
    /// # Note
    /// - The types of a schema file are in one module, so their names differ.
    /// - The fields of a struct or a message are properties of one object, so their names differ.
    /// - So do the methods of the elements of its lists, arrays, sets & maps. (ex: `setNamesAt`)
    /// - The cases of an enum or a variant are strings of one type, so their names differ.
    /// - The calls of a service are methods of one interface, so their names differ.
    pub(crate) fn check_names(&self, project: &LinkedProject) -> Result<(), GenError> {
        for (mod_path, schema_file) in project.schema_files() {
            let errors: NameErrors<'_> = NameErrors::new(self.language(), mod_path);
            self.check_type_names(errors, schema_file)?;
            for type_dec in schema_file.type_decs() {
                self.check_member_names(errors, type_dec)?;
            }
        }
        Ok(())
    }

    /// Checks that the types of the `schema_file` don't make the same name.
    ///
    /// # Note
    /// - A service makes the names of its interface, the class that dispatches it & its client.
    /// - A struct, a message or a variant makes the names of its forms too. (ex: `PointRef`)
    fn check_type_names(
        &self,
        errors: NameErrors<'_>,
        schema_file: &SchemaFile,
    ) -> Result<(), GenError> {
        errors.check_types(
            schema_file
                .type_decs()
                .iter()
                .flat_map(|type_dec: &TypeDec| {
                    self.type_dec_names(type_dec)
                        .into_iter()
                        .map(|name: String| (type_dec.type_name(), name))
                }),
        )
    }

    /// Checks that the members of the `type_dec` don't make the same name.
    fn check_member_names(
        &self,
        errors: NameErrors<'_>,
        type_dec: &TypeDec,
    ) -> Result<(), GenError> {
        let type_name: TypeNameRef<'_> = type_dec.type_name();
        match type_dec {
            TypeDec::Struct(structure) => errors.check_fields(
                type_name,
                self.field_names(structure.fields(), StructField::base_type_tag),
            ),
            TypeDec::Message(message) => errors.check_fields(
                type_name,
                self.field_names(message.fields(), MessageField::type_tag),
            ),
            TypeDec::Enum(enumeration) => {
                errors.check_cases(type_name, self.case_names(enumeration.cases()))
            }
            TypeDec::Variant(variant) => {
                errors.check_cases(type_name, self.case_names(variant.cases()))
            }
            TypeDec::Service(service) => errors.check_calls(
                type_name,
                service
                    .calls()
                    .iter()
                    .map(|call: &ServiceCall| (call.call_name(), self.call_name(call))),
            ),
        }
    }

    /// Gets the names in the code of each of the `fields`, with its name in the schema.
    ///
    /// # Note
    /// - A field is a property, & a list, an array, a set or a map has the methods of its elements too.
    /// - The `type_tag` fn gets the type of a field, without the `option` of an optional struct field.
    fn field_names<'a, F, T>(&self, fields: &'a [F], type_tag: T) -> Vec<(FieldNameRef<'a>, String)>
    where
        F: WithConfig + WithFieldName,
        T: Fn(&'a F) -> &'a TypeTag,
    {
        fields
            .iter()
            .flat_map(|field: &'a F| {
                let name: String = self.field_name(field);
                let methods: Vec<String> =
                    self.element_setter_names(name.as_str(), type_tag(field));
                std::iter::once(name)
                    .chain(methods)
                    .map(|name: String| (field.field_name(), name))
                    .collect::<Vec<(FieldNameRef<'a>, String)>>()
            })
            .collect()
    }

    /// Gets the name in the code of each of the `cases`, with its name in the schema.
    fn case_names<'a, C>(&self, cases: &'a [C]) -> Vec<(CaseNameRef<'a>, String)>
    where
        C: WithConfig + WithCaseName,
    {
        cases
            .iter()
            .map(|case: &C| (case.case_name(), self.case_name(case).to_string()))
            .collect()
    }
}
