use crate::Docs;
use crate::csharp::{CSharpContext, CSharpField, CSharpGenerator};
use code_gen::csharp::{
    Access, Class, Field, Modifier, Property, Struct, WithAccess, WithComments, WithFields,
    WithFunctions, WithModifiers, WithProperties,
};
use code_gen::{Statement, WithStatements};
use proto_packet_tree::{
    Message, MessageField, QualifiedNameRef, TypeDec, WithFieldName, WithTypeTag,
};

impl CSharpGenerator {
    //! Message

    /// Generates the class & the codec of the `message` with the linked `name`.
    pub(crate) fn gen_message(
        &self,
        context: &CSharpContext,
        name: QualifiedNameRef<'_>,
        type_dec: &TypeDec,
        message: &Message,
    ) -> Vec<String> {
        let type_ident: &str = self.type_ident(message);
        let type_path: String = context.type_path(name);
        let codec_path: String = context.codec_path(name);
        let fields: Vec<CSharpField> = self.message_fields(message);
        let mut class: Class = self
            .packet_class(type_path.as_str(), type_ident)
            .with_modifier(Modifier::Sealed)
            .with_field(
                Field::from(("_unknownFields", "global::ProtoPacket.UnknownFields?"))
                    .with_access(Access::Internal),
            );
        self.add_docs(&mut class, &Docs::of_type(type_dec), None);
        for field in &fields {
            class.add_property(self.field_property(context, field));
        }
        class.add_property(self.unknown_fields_property());
        self.add_class_members(&mut class, type_path.as_str(), codec_path.as_str());
        let codec: Struct =
            self.gen_message_codec(context, &fields, type_path.as_str(), type_ident);
        vec![class.to_code(), codec.to_code()]
    }

    /// Gets the fields of the `message`, in the declared order.
    fn message_fields<'a>(&self, message: &'a Message) -> Vec<CSharpField<'a>> {
        let type_ident: &str = self.type_ident(message);
        message
            .fields()
            .iter()
            .map(|field: &MessageField| {
                let name: &str = field.field_name().value();
                let ident: String = self.field_ident(field, type_ident, true);
                let tag_number: u16 = field.tag_number().get();
                CSharpField::new(
                    name,
                    ident,
                    field.type_tag(),
                    true,
                    tag_number,
                    Docs::of_member(field),
                )
            })
            .collect()
    }

    /// Creates the `UnknownFields` property of a message.
    fn unknown_fields_property(&self) -> Property {
        Property::from(("UnknownFields", "global::ProtoPacket.UnknownFields"))
            .with_comment(" Gets the fields that the type doesn't know, by tag number.")
            .with_access(Access::Public)
            .with_expression("_unknownFields ??= new global::ProtoPacket.UnknownFields()")
    }

    /// Generates the codec of a message with the `fields` & the C# `type_path`.
    fn gen_message_codec(
        &self,
        context: &CSharpContext,
        fields: &[CSharpField],
        type_path: &str,
        type_ident: &str,
    ) -> Struct {
        let compare: String = format!(
            "return global::ProtoPacket.Packet.CompareEncoded<{type_path}, {}>(x, y)",
            self.codec_ident(type_ident)
        );
        self.codec_struct(type_path, type_ident)
            .with_property(self.codec_size(None))
            .with_function(self.gen_message_write(context, fields, type_path))
            .with_function(self.gen_message_read(context, fields, type_path))
            .with_function(self.codec_compare(type_path).with_semi(compare))
            .with_function(self.fields_are_equal(context, fields, type_path, true))
            .with_function(self.fields_hash(context, fields, type_path, true))
            .with_function(self.fields_write_json(context, fields, type_path, true))
            .with_function(self.gen_message_read_json(context, fields, type_path))
    }
}
