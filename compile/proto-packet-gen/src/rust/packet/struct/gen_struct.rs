use crate::rust::{
    Form, MemberContext, ProjectContext, RustGenerator, StructContext, StructFieldContext,
};
use crate::{FieldLayout, FieldPresence, SchemaWriter, StructLayout};
use code_gen::Block;
use proto_packet_tree::{
    QualifiedNameRef, Struct, StructField, TypeTag, WithDeprecated, WithFieldName, WithTypeName,
    WithTypeTag,
};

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
        let mut block: Block = self.gen_field_lints(context);
        match form {
            Form::Native => self.gen_struct_native(context, &mut block),
            Form::Ref => self.gen_struct_ref(context, &mut block),
            Form::Mut => self.gen_struct_mut(context, &mut block),
            Form::Buf => self.gen_struct_buf(context, &mut block),
            Form::View => self.gen_view(context, Vec::default(), &mut block),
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
        let fields: Vec<StructFieldContext> =
            self.struct_field_contexts(project_context, structure, &layout);
        StructContext::new(
            structure.type_name().to_string(),
            Self::LANGUAGE.type_name(structure).to_string(),
            SchemaWriter.struct_text(structure),
            fields,
            layout,
            project_context.levels().named_levels(name),
        )
        .with_copy(project_context.copy_types().contains(name.value()))
        .with_builder_borrowed(project_context.is_builder_borrowed(name))
        .with_deprecated(structure.is_deprecated())
    }

    /// Creates the context of each field of the `structure` with the `layout`.
    fn struct_field_contexts(
        &self,
        project_context: &ProjectContext,
        structure: &Struct,
        layout: &StructLayout,
    ) -> Vec<StructFieldContext> {
        structure
            .fields()
            .iter()
            .zip(layout.fields().iter().zip(layout.presences()))
            .map(
                |(field, (field_layout, presence)): (
                    &StructField,
                    (&FieldLayout, &FieldPresence),
                )| {
                    self.struct_field_context(project_context, field, *field_layout, *presence)
                },
            )
            .collect()
    }

    /// Creates the context of the struct `field` with its `layout` and its `presence`.
    ///
    /// # Note
    /// - An optional field is the type of its base, in an `Option`.
    fn struct_field_context(
        &self,
        project_context: &ProjectContext,
        field: &StructField,
        layout: FieldLayout,
        presence: FieldPresence,
    ) -> StructFieldContext {
        let type_tag: &TypeTag = field.base_type_tag();
        let member: MemberContext = self.member_context(
            project_context,
            field,
            field.field_name().value(),
            type_tag,
            field.is_boxed(),
            presence.is_optional(),
        );
        StructFieldContext::new(member, layout, presence)
    }
}
