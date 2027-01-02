use crate::{Import, QualifiedName, TreeError, TypeDec, TypeNameRef, TypeTag, WithTypeName};

/// A schema file.
///
/// # Contract
/// - No two imports have the same type name.
/// - No two type declarations have the same name.
/// - No import has the type name of a type declaration.
#[must_use]
#[derive(Clone, Eq, PartialEq, Hash, Debug, Default)]
pub struct SchemaFile {
    imports: Vec<Import>,
    type_decs: Vec<TypeDec>,
}

impl SchemaFile {
    //! Imports

    /// Gets the imports.
    pub fn imports(&self) -> &[Import] {
        self.imports.as_slice()
    }

    /// Gets the import with the type `name`.
    #[must_use]
    pub fn import_with_name(&self, name: &str) -> Option<&Import> {
        self.imports
            .iter()
            .find(|import: &&Import| import.type_name() == name)
    }

    /// Adds the `import`.
    pub fn add_import(&mut self, import: Import) -> Result<(), TreeError> {
        self.can_add_import(&import)?;
        self.imports.push(import);
        Ok(())
    }

    /// Takes the imports.
    pub fn take_imports(&mut self) -> Vec<Import> {
        std::mem::take(&mut self.imports)
    }

    /// Checks if the `import` can be added.
    fn can_add_import(&self, import: &Import) -> Result<(), TreeError> {
        if self.import_with_name(&import.type_name()).is_some() {
            return Err(TreeError::DuplicateImportName {
                type_name: import.type_name().into_owned(),
            });
        }
        if self.type_dec_with_name(&import.type_name()).is_some() {
            return Err(TreeError::ImportNameConflict {
                type_name: import.type_name().into_owned(),
            });
        }
        Ok(())
    }
}

impl SchemaFile {
    //! Type Declarations

    /// Gets the type declarations.
    pub fn type_decs(&self) -> &[TypeDec] {
        self.type_decs.as_slice()
    }

    /// Gets the type declaration with the `name`.
    #[must_use]
    pub fn type_dec_with_name(&self, name: &str) -> Option<&TypeDec> {
        self.type_decs
            .iter()
            .find(|type_dec: &&TypeDec| type_dec.type_name() == name)
    }

    /// Maps the type tag of each member of the type declarations with the `map` function.
    ///
    /// # Note
    /// - A member is a field, a case, or the request or the response of a call.
    /// - The `map` function gets the name of the type, the name of the member and its type tag.
    ///
    /// # Errors
    /// Returns the first error of the `map` function without changing the schema file.
    pub fn try_map_type_tags<E, F>(&mut self, mut map: F) -> Result<(), E>
    where
        F: FnMut(TypeNameRef<'_>, &str, &TypeTag) -> Result<TypeTag, E>,
    {
        let mut mapped: Vec<TypeTag> = Vec::default();
        for type_dec in &self.type_decs {
            type_dec.collect_type_tags(&mut map, &mut mapped)?;
        }
        let mut iter = mapped.into_iter();
        for type_dec in &mut self.type_decs {
            type_dec.apply_type_tags(&mut iter);
        }
        Ok(())
    }

    /// Maps the name of the service of each sub-service of the type declarations with the `map`
    /// function.
    ///
    /// # Note
    /// - The `map` function gets the name of the type, the name of the sub-service and the name of
    ///   its service.
    ///
    /// # Errors
    /// Returns the first error of the `map` function without changing the schema file.
    pub fn try_map_sub_services<E, F>(&mut self, mut map: F) -> Result<(), E>
    where
        F: FnMut(TypeNameRef<'_>, &str, &QualifiedName) -> Result<QualifiedName, E>,
    {
        let mut mapped: Vec<QualifiedName> = Vec::default();
        for type_dec in &self.type_decs {
            type_dec.collect_sub_services(&mut map, &mut mapped)?;
        }
        let mut iter = mapped.into_iter();
        for type_dec in &mut self.type_decs {
            type_dec.apply_sub_services(&mut iter);
        }
        Ok(())
    }

    /// Adds the `type_dec`.
    pub fn add_type_dec(&mut self, type_dec: TypeDec) -> Result<(), TreeError> {
        self.can_add_type_dec(&type_dec)?;
        self.type_decs.push(type_dec);
        Ok(())
    }

    /// Checks if the `type_dec` can be added.
    fn can_add_type_dec(&self, type_dec: &TypeDec) -> Result<(), TreeError> {
        if self.type_dec_with_name(&type_dec.type_name()).is_some() {
            return Err(TreeError::DuplicateTypeName {
                type_name: type_dec.type_name().into_owned(),
            });
        }
        if self.import_with_name(&type_dec.type_name()).is_some() {
            return Err(TreeError::ImportNameConflict {
                type_name: type_dec.type_name().into_owned(),
            });
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        CallName, CaseName, FieldName, GeneralType, IntegerType, Message, MessageField, Service,
        ServiceCall, Struct, StructField, SubService, TypeName, Variant, VariantCase,
    };
    use std::num::NonZeroU16;

    #[test]
    fn try_map_type_tags_is_atomic_on_error() {
        let mut file: SchemaFile = SchemaFile::default();
        let mut structure: Struct = Struct::new(TypeName::new("First").unwrap());
        structure
            .add_field(StructField::new(
                FieldName::new("a").unwrap(),
                TypeTag::from(IntegerType::UnsignedInt8),
            ))
            .unwrap();
        file.add_type_dec(TypeDec::from(structure)).unwrap();

        let mut message: Message = Message::new(TypeName::new("Second").unwrap());
        message
            .add_field(MessageField::new(
                FieldName::new("b").unwrap(),
                TypeTag::from(IntegerType::UnsignedInt16),
                NonZeroU16::new(1).unwrap(),
            ))
            .unwrap();
        file.add_type_dec(TypeDec::from(message)).unwrap();

        let mut variant: Variant = Variant::new(TypeName::new("Third").unwrap());
        variant
            .add_case(VariantCase::new(
                CaseName::new("Empty").unwrap(),
                None,
                NonZeroU16::new(1).unwrap(),
            ))
            .unwrap();
        variant
            .add_case(VariantCase::new_boxed(
                CaseName::new("Value").unwrap(),
                TypeTag::from(IntegerType::UnsignedInt32),
                NonZeroU16::new(2).unwrap(),
            ))
            .unwrap();
        file.add_type_dec(TypeDec::from(variant)).unwrap();

        let mut service: Service = Service::new(TypeName::new("Api").unwrap());
        service
            .add_call(ServiceCall::new(
                CallName::new("ping").unwrap(),
                TypeTag::from(GeneralType::Boolean),
                TypeTag::from(GeneralType::String),
            ))
            .unwrap();
        file.add_type_dec(TypeDec::from(service)).unwrap();

        let original: SchemaFile = file.clone();
        let result: Result<(), &str> = file.try_map_type_tags(|_, member, type_tag| {
            if member == "ping" && *type_tag == TypeTag::from(GeneralType::String) {
                Err("boom")
            } else {
                Ok(TypeTag::from(GeneralType::Uuid))
            }
        });
        assert_eq!(result, Err("boom"));
        assert_eq!(file, original);
    }

    #[test]
    fn try_map_sub_services_is_atomic_on_error() {
        let mut file: SchemaFile = SchemaFile::default();
        let mut first: Service = Service::new(TypeName::new("First").unwrap());
        first
            .add_sub_service(SubService::new(
                CallName::new("a").unwrap(),
                QualifiedName::new("A").unwrap(),
            ))
            .unwrap();
        file.add_type_dec(TypeDec::from(first)).unwrap();

        let mut second: Service = Service::new(TypeName::new("Second").unwrap());
        second
            .add_sub_service(SubService::new(
                CallName::new("b").unwrap(),
                QualifiedName::new("B").unwrap(),
            ))
            .unwrap();
        file.add_type_dec(TypeDec::from(second)).unwrap();

        let original: SchemaFile = file.clone();
        let result: Result<(), &str> = file.try_map_sub_services(|_, member, _| {
            if member == "b" {
                Err("boom")
            } else {
                Ok(QualifiedName::new("mod_a.A").unwrap())
            }
        });
        assert_eq!(result, Err("boom"));
        assert_eq!(file, original);
    }
}
