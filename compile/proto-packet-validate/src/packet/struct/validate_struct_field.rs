use crate::{SchemaFileValidator, ValidateError};
use proto_packet_parse::StructFieldTree;
use proto_packet_tree::{FieldName, StructField, TypeTag, WithConfig, WithDeprecated, WithTypeTag};

impl SchemaFileValidator<'_> {
    //! Struct Fields

    /// Validates a struct field.
    pub fn validate_struct_field(
        &self,
        tree: &StructFieldTree,
    ) -> Result<StructField, ValidateError> {
        let field_name: FieldName = self.validate_name(tree.field_name)?;
        let type_tag: TypeTag = self.validate_type_tag(&tree.type_tag)?;
        let is_boxed: bool = self.validate_box(tree.boxed, &type_tag)?;
        let mut field: StructField = StructField::new(field_name, type_tag)
            .with_boxed(is_boxed)
            .with_config(self.validate_config(&tree.config)?)
            .with_deprecated(tree.deprecated.is_some());
        self.add_comments(&mut field, &tree.comments);
        Ok(field)
    }
}
