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
        let mut type_decs: Vec<TypeDec> = self.type_decs.clone();
        for type_dec in &mut type_decs {
            type_dec.try_map_type_tags(&mut map)?;
        }
        self.type_decs = type_decs;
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
        let mut type_decs: Vec<TypeDec> = self.type_decs.clone();
        for type_dec in &mut type_decs {
            type_dec.try_map_sub_services(&mut map)?;
        }
        self.type_decs = type_decs;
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
        Config, ConfigValue, Enum, Message, MessageField, ModPath, Service, ServiceCall, Struct,
        StructField, SubService, TypeName, Variant, VariantCase, WithComments, WithConfig,
        WithDeprecated, call_name, case_name, config_name, field_name, mod_path, qualified_name,
        tag, type_name,
    };
    use std::convert::Infallible;

    /// Creates a schema file with each kind of member. Its named types start with the `prefix`.
    fn schema_file(prefix: &str) -> SchemaFile {
        let name = |name: &str| qualified_name(&format!("{prefix}{name}"));
        let mut structure: Struct = Struct::new(type_name("Point"));
        structure
            .add_field(StructField::new(field_name("x"), TypeTag::from(name("A"))))
            .expect("the field is new");
        let mut message: Message = Message::new(type_name("Note"));
        message
            .add_field(MessageField::new(
                field_name("text"),
                TypeTag::from(name("B")),
                tag(1),
            ))
            .expect("the field is new");
        let mut variant: Variant = Variant::new(type_name("Shape"));
        variant
            .add_case(VariantCase::new(case_name("Empty"), None, tag(1)))
            .expect("the case is new");
        variant
            .add_case(VariantCase::new_boxed(
                case_name("Circle"),
                TypeTag::from(name("C")),
                tag(2),
            ))
            .expect("the case is new");
        let mut service: Service = Service::new(type_name("Api"));
        service
            .add_call(ServiceCall::new(
                call_name("ping"),
                TypeTag::from(name("D")),
                TypeTag::from(name("E")),
            ))
            .expect("the call is new");
        for (call, service_name) in [("admin", "F"), ("users", "G")] {
            service
                .add_sub_service(SubService::new(call_name(call), name(service_name)))
                .expect("the sub-service is new");
        }
        let mut file: SchemaFile = SchemaFile::default();
        for type_dec in [
            TypeDec::from(structure),
            TypeDec::from(message),
            TypeDec::from(variant),
            TypeDec::from(service),
        ] {
            file.add_type_dec(type_dec).expect("the type is new");
        }
        file
    }

    #[test]
    fn maps_every_type_and_sub_service() {
        let mut file: SchemaFile = schema_file("");
        let mut seen: Vec<String> = Vec::default();
        let result: Result<(), Infallible> = file.try_map_type_tags(
            |type_name: TypeNameRef<'_>, member: &str, type_tag: &TypeTag| {
                seen.push(format!("{type_name}.{member} {type_tag}"));
                Ok(TypeTag::from(qualified_name(&format!("shop.{type_tag}"))))
            },
        );
        assert_eq!(result, Ok(()));
        let result: Result<(), Infallible> = file.try_map_sub_services(
            |type_name: TypeNameRef<'_>, call: &str, service_name: &QualifiedName| {
                seen.push(format!("{type_name}.{call} {service_name}"));
                Ok(qualified_name(&format!("shop.{service_name}")))
            },
        );
        assert_eq!(result, Ok(()));
        assert_eq!(
            seen,
            [
                "Point.x A",
                "Note.text B",
                "Shape.Circle C",
                "Api.ping D",
                "Api.ping E",
                "Api.admin F",
                "Api.users G",
            ]
        );
        assert_eq!(file, schema_file("shop."));
    }

    #[test]
    fn stays_the_same_when_a_map_fails() {
        let original: SchemaFile = schema_file("");
        let mut file: SchemaFile = original.clone();
        let result: Result<(), String> = file.try_map_type_tags(
            |_: TypeNameRef<'_>, _: &str, type_tag: &TypeTag| match type_tag.to_string() {
                name if name == "E" => Err(name),
                _ => Ok(type_tag.clone().to_option()),
            },
        );
        assert_eq!(result, Err("E".to_string()));
        assert_eq!(file, original);

        let result: Result<(), String> = file.try_map_sub_services(
            |_: TypeNameRef<'_>, _: &str, name: &QualifiedName| match name.value() {
                "G" => Err(name.to_string()),
                _ => Ok(qualified_name("shop.Other")),
            },
        );
        assert_eq!(result, Err("G".to_string()));
        assert_eq!(file, original);
    }

    #[test]
    fn rejects_names_that_are_taken() {
        let mut file: SchemaFile = SchemaFile::default();
        let mod_path: ModPath = mod_path("core.money");
        let amount: TypeName = type_name("Amount");
        let import: Import = Import::new(mod_path.to_ref(), amount.to_ref());
        file.add_import(import.clone()).expect("the import is new");
        assert_eq!(file.imports(), std::slice::from_ref(&import));
        assert_eq!(file.import_with_name("Amount"), Some(&import));
        assert_eq!(file.import_with_name("Missing"), None);

        assert_eq!(
            file.add_import(Import::new(mod_path.to_ref(), amount.to_ref())),
            Err(TreeError::DuplicateImportName {
                type_name: amount.clone(),
            })
        );
        assert_eq!(
            file.add_type_dec(TypeDec::from(Struct::new(amount.clone()))),
            Err(TreeError::ImportNameConflict {
                type_name: amount.clone(),
            })
        );

        let mut order: TypeDec = TypeDec::from(Struct::new(type_name("Order")));
        order.add_comment("An order.");
        let mut config: Config = Config::default();
        config
            .add_value(config_name("rust.copy"), ConfigValue::Bool(true))
            .expect("the config is new");
        order.set_config(config.clone());
        order.set_deprecated(true);
        assert_eq!(order.keyword(), "struct");
        assert_eq!(order.comments(), &["An order.".to_string()]);
        assert_eq!(order.config(), &config);
        assert!(order.is_deprecated());

        file.add_type_dec(order.clone()).expect("the type is new");
        assert_eq!(file.type_decs(), std::slice::from_ref(&order));
        assert_eq!(file.type_dec_with_name("Order"), Some(&order));
        assert_eq!(file.type_dec_with_name("Missing"), None);
        assert_eq!(
            file.add_type_dec(TypeDec::from(Enum::new(type_name("Order")))),
            Err(TreeError::DuplicateTypeName {
                type_name: type_name("Order"),
            })
        );

        let aliased_conflict: Import = Import::new(mod_path.to_ref(), type_name("Other").to_ref())
            .with_alias(type_name("Order"));
        assert_eq!(
            file.add_import(aliased_conflict),
            Err(TreeError::ImportNameConflict {
                type_name: type_name("Order"),
            })
        );

        let taken: Vec<Import> = file.take_imports();
        assert_eq!(taken, vec![import]);
        assert!(file.imports().is_empty());

        assert_eq!(
            TypeDec::from(Message::new(type_name("M"))).keyword(),
            "message"
        );
        assert_eq!(TypeDec::from(Enum::new(type_name("E"))).keyword(), "enum");
        assert_eq!(
            TypeDec::from(Variant::new(type_name("V"))).keyword(),
            "variant"
        );
        assert_eq!(
            TypeDec::from(Service::new(type_name("S"))).keyword(),
            "service"
        );
    }
}
