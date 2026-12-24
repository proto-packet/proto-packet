use crate::csharp::packet::forms::{FieldRewrite, FormNames};
use crate::csharp::{CSharpContext, CSharpField, CSharpGenerator, ValueForm, ViewSource};
use code_gen::csharp::{
    Access, Class, Field, Function, IfStatement, Modifier, Property, Struct, WithAccess,
    WithBaseTypes, WithComments, WithFields, WithFunctions, WithModifiers, WithProperties,
};
use code_gen::{Block, WithStatements};

impl CSharpGenerator {
    //! Constants

    /// The runtime functions of the fields of an encoded message.
    pub(crate) const ENCODED_MESSAGES: &str = "global::ProtoPacket.Codecs.EncodedMessages";
}

impl CSharpGenerator {
    //! Message Forms

    /// Generates the ref of a message with the `names` and the `fields`.
    pub(super) fn gen_message_ref(
        &self,
        context: &CSharpContext,
        names: &FormNames,
        fields: &[CSharpField],
    ) -> Struct {
        let mut tags: Vec<u16> = fields.iter().map(CSharpField::tag_number).collect();
        tags.sort_unstable();
        let tags: Vec<String> = tags.iter().map(u16::to_string).collect();
        let mut result: Struct = self.ref_struct(names).with_field(
            Field::from(("_knownTags", "ushort[]"))
                .with_comment(" The tag numbers of the fields that the type knows, in order.")
                .with_access(Access::Internal)
                .with_modifier(Modifier::Static)
                .with_modifier(Modifier::Readonly)
                .with_initializer(format!("[{}]", tags.join(", "))),
        );
        for field in fields {
            let read: String =
                format!("{}.ReadRef(value)", context.ref_codec_of(field.value_tag()));
            let condition: String = format!(
                "{}.TryGet(_bytes, {}, out {} value)",
                Self::ENCODED_MESSAGES,
                field.tag_number(),
                CSharpContext::MEMORY
            );
            let value: String = self.present_ref(context, field, condition, read);
            result.add_property(self.ref_property(context, field, value));
        }
        result.add_property(
            Property::from(("UnknownFields", "global::ProtoPacket.UnknownFieldsRef"))
                .with_comment(" Gets the fields that the type doesn't know, by tag number.")
                .with_access(Access::Public)
                .with_expression("new global::ProtoPacket.UnknownFieldsRef(_bytes, _knownTags)"),
        );
        for property in self.field_view_properties(context, names, fields, ViewSource::Ref, "") {
            result.add_property(property);
        }
        result.with_function(self.ref_field_function(fields))
    }

    /// Generates the buffer of a message with the `names` and the `fields`.
    pub(super) fn gen_message_buf(
        &self,
        context: &CSharpContext,
        names: &FormNames,
        fields: &[CSharpField],
    ) -> Class {
        let mut result: Class = self.buf_class(names, false).with_base_type(Self::MESSAGE);
        for field in fields {
            result.add_function(self.message_setter(context, field));
        }
        for field in fields {
            let rewrite: FieldRewrite = FieldRewrite::Message {
                tag: field.tag_number(),
            };
            for setter in self.rewritten_element_setters(context, field, rewrite) {
                result.add_function(setter);
            }
        }
        for function in self.buf_field_functions(names) {
            result.add_function(function);
        }
        for property in
            self.field_view_properties(context, names, fields, ViewSource::Ref, "AsRef().")
        {
            result.add_property(property);
        }
        result
    }

    /// Creates the setter of the `field` of a buffer of a message.
    ///
    /// # Note
    /// - An absent value removes the field.
    fn message_setter(&self, context: &CSharpContext, field: &CSharpField) -> Function {
        let tag: u16 = field.tag_number();
        let set: String = format!(
            "{}.Set<{}, {}>(ref _bytes, {tag}, present)",
            Self::ENCODED_MESSAGES,
            context.type_of(field.value_tag()),
            context.codec_of(field.value_tag())
        );
        let clear: String = format!("{}.Clear(ref _bytes, {tag})", Self::ENCODED_MESSAGES);
        self.setter_function(context, field).with_statement(
            IfStatement::from(field.value_binding(context, "value", "present"))
                .with_success_statements(Block::default().with_semi(set))
                .with_else_statements(Block::default().with_semi(clear)),
        )
    }

    /// Generates the builder of a message with the `names` and the `fields`.
    pub(super) fn gen_message_builder(
        &self,
        context: &CSharpContext,
        names: &FormNames,
        fields: &[CSharpField],
    ) -> Struct {
        let type_ident: &str = names.type_ident();
        let mut result: Struct = Struct::from(names.builder_ident())
            .with_comment(format!(
                " A builder of an encoded <see cref=\"{type_ident}\"/>, from the values of the \
                 program."
            ))
            .with_access(Access::Public)
            .with_modifier(Modifier::Readonly)
            .with_base_type(self.encoder_interface(names));
        for field in fields {
            result.add_property(self.builder_property(context, field));
        }
        result.add_property(
            Property::from(("UnknownFields", "global::ProtoPacket.UnknownFields?"))
                .with_comment(
                    " Gets or inits the fields that the type doesn't know, which are written too.",
                )
                .with_access(Access::Public)
                .with_accessor("get")
                .with_accessor("init"),
        );
        self.add_builder_members(&mut result, names, None);
        result.add_function(self.fields_builder_from(
            context,
            names,
            fields,
            Some("UnknownFields = value._unknownFields"),
        ));
        let mut write: Function = self.encoder_write(names);
        self.add_message_write(&mut write, context, fields, ValueForm::Builder);
        result.with_function(write)
    }
}
