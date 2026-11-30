use crate::{SchemaFileValidator, ValidateError};
use proto_packet_parse::TypeDecTree;
use proto_packet_tree::TypeDec;

impl SchemaFileValidator<'_> {
    //! Type Declarations

    /// Validates a type declaration.
    pub fn validate_type_dec(&self, tree: &TypeDecTree) -> Result<TypeDec, Vec<ValidateError>> {
        match tree {
            TypeDecTree::Struct(structure) => Ok(self.validate_type_body(structure)?.into()),
            TypeDecTree::Message(message) => Ok(self.validate_type_body(message)?.into()),
            TypeDecTree::Enum(enumeration) => Ok(self.validate_type_body(enumeration)?.into()),
            TypeDecTree::Variant(variant) => Ok(self.validate_type_body(variant)?.into()),
            TypeDecTree::Service(service) => Ok(self.validate_type_body(service)?.into()),
        }
    }
}
