use crate::rust::RustGenerator;
use code_gen::rust::WithAttributes;
use proto_packet_tree::{Project, TypeDec, WithDeprecated};

impl RustGenerator {
    //! Deprecated

    /// Adds the `deprecated` attribute to the `item` if it `is_deprecated`.
    pub(crate) fn add_deprecated<T>(&self, item: &mut T, is_deprecated: bool)
    where
        T: WithAttributes,
    {
        if is_deprecated {
            item.add_attribute("deprecated");
        }
    }

    /// Adds the `deprecated` attribute to the `item` if it `is_deprecated`. Returns the item.
    pub(crate) fn with_deprecated<T>(&self, mut item: T, is_deprecated: bool) -> T
    where
        T: WithAttributes,
    {
        self.add_deprecated(&mut item, is_deprecated);
        item
    }

    /// Checks if a type declaration, a field, a case or a call of the `project` is deprecated.
    pub(crate) fn is_any_deprecated(&self, project: &Project) -> bool {
        project
            .schema_files()
            .flat_map(|(_, schema_file)| schema_file.type_decs())
            .any(|type_dec: &TypeDec| {
                type_dec.is_deprecated() || self.has_deprecated_member(type_dec)
            })
    }

    /// Checks if a field, a case or a call of the `type_dec` is deprecated.
    fn has_deprecated_member(&self, type_dec: &TypeDec) -> bool {
        match type_dec {
            TypeDec::Struct(structure) => {
                structure.fields().iter().any(WithDeprecated::is_deprecated)
            }
            TypeDec::Message(message) => message.fields().iter().any(WithDeprecated::is_deprecated),
            TypeDec::Enum(enumeration) => enumeration
                .cases()
                .iter()
                .any(WithDeprecated::is_deprecated),
            TypeDec::Variant(variant) => variant.cases().iter().any(WithDeprecated::is_deprecated),
            TypeDec::Service(service) => service.calls().iter().any(WithDeprecated::is_deprecated),
        }
    }
}
