use crate::rust::{Form, ProjectContext, RustGenerator, StructContext, StructFieldContext};
use crate::{FieldLayout, FieldPresence, SchemaWriter, StructLayout};
use code_gen::Block;
use code_gen::rust::RustType;
use proto_packet_tree::{
    QualifiedName, QualifiedNameRef, Struct, StructField, TypeTag, WithFieldName, WithTypeName,
    WithTypeTag,
};
use std::collections::BTreeSet;

impl RustGenerator {
    //! Structs

    /// Generates the code of each form of the `structure` with the `name`.
    pub(crate) fn gen_struct(
        &self,
        project_context: &ProjectContext,
        name: QualifiedNameRef<'_>,
        structure: &Struct,
    ) -> Vec<(Form, Block)> {
        let context: StructContext = self
            .struct_context(project_context, name, structure)
            .with_plain(project_context.plain_struct(name));
        Form::STRUCT
            .iter()
            .map(|form: &Form| (*form, self.gen_struct_form(&context, *form)))
            .collect()
    }

    /// Generates the code of the `form` of the struct.
    fn gen_struct_form(&self, context: &StructContext, form: Form) -> Block {
        let mut block: Block = self.gen_lints(context);
        match form {
            Form::Native => self.gen_struct_native(context, &mut block),
            Form::Ref => self.gen_struct_ref(context, &mut block),
            Form::Mut => self.gen_struct_mut(context, &mut block),
            Form::Buf => self.gen_struct_buf(context, &mut block),
            Form::View => self.gen_view(context, &mut block),
            Form::ViewMut => self.gen_struct_view_mut(context, &mut block),
            Form::Builder => self.gen_struct_builder(context, &mut block),
        }
        block
    }

    /// Creates the context of the `structure` with the `name`, in the `project_context`.
    fn struct_context(
        &self,
        project_context: &ProjectContext,
        name: QualifiedNameRef<'_>,
        structure: &Struct,
    ) -> StructContext {
        let layout: StructLayout = StructLayout::new(project_context.layout(), structure);
        let copy_types: &BTreeSet<QualifiedName> = project_context.copy_types();
        let fields: Vec<StructFieldContext> =
            structure
                .fields()
                .iter()
                .zip(layout.fields().iter().zip(layout.presences()))
                .map(
                    |(field, (field_layout, presence)): (
                        &StructField,
                        (&FieldLayout, &FieldPresence),
                    )| {
                        let (type_tag, _): (&TypeTag, bool) =
                            StructLayout::field_type(field.type_tag());
                        let rust_type: RustType = self.rust_type(type_tag);
                        let is_boxed: bool =
                            self.is_field_boxed(project_context, field.is_boxed(), type_tag);
                        let rust_name: &str = self.rust_name(field, field.field_name().value());
                        StructFieldContext::new(
                            field.field_name().to_string(),
                            rust_name.to_string(),
                            self.ident(rust_name),
                            type_tag.clone(),
                            self.field_kind(project_context, type_tag),
                            project_context.levels().type_levels(type_tag),
                            if presence.is_optional() {
                                rust_type.to_option()
                            } else {
                                rust_type
                            },
                            !is_boxed && self.is_type_copy(copy_types, type_tag),
                            *field_layout,
                            *presence,
                        )
                        .with_boxed(is_boxed)
                        .with_builder_type(self.builder_type(project_context, type_tag, is_boxed))
                    },
                )
                .collect();
        StructContext::new(
            structure.type_name().to_string(),
            self.rust_name(structure, structure.type_name().value())
                .to_string(),
            SchemaWriter.struct_text(structure),
            fields,
            layout,
            project_context.levels().named_levels(name),
        )
    }
}
