use crate::Docs;
use crate::csharp::packet::forms::FormNames;
use crate::csharp::{CSharpContext, CSharpField, CSharpGenerator, ViewSource};
use code_gen::csharp::{
    Access, Class, Field, Interface, Modifier, Property, Struct, WithAccess, WithBaseTypes,
    WithComments, WithFields, WithFunctions, WithModifiers, WithProperties,
};
use code_gen::{Statement, WithStatements};
use proto_packet_tree::{
    Message, MessageField, QualifiedNameRef, TypeDec, WithDeprecated, WithFieldName, WithTypeTag,
};

impl CSharpGenerator {
    //! Message

    /// Generates the class, the codec and the forms of the `message` with the linked `name`.
    pub(crate) fn gen_message(
        &self,
        context: &CSharpContext,
        name: QualifiedNameRef<'_>,
        type_dec: &TypeDec,
        message: &Message,
    ) -> Vec<String> {
        let type_ident: &str = self.type_ident(message);
        let names: FormNames = self.form_names(context, name, type_ident);
        let type_path: &str = names.type_path();
        let fields: Vec<CSharpField> = self.message_fields(message);
        let mut class: Class = self
            .packet_class(type_path, type_ident)
            .with_modifier(Modifier::Sealed)
            .with_base_type(names.view_path())
            .with_base_type(Self::MESSAGE)
            .with_field(
                Field::from(("_unknownFields", "global::ProtoPacket.UnknownFields?"))
                    .with_access(Access::Internal),
            );
        let is_deprecated: bool = type_dec.is_deprecated();
        self.add_docs(&mut class, &Docs::of_type(type_dec), None);
        self.add_obsolete(&mut class, is_deprecated);
        for field in &fields {
            class.add_property(self.field_property(context, field));
        }
        class.add_property(self.unknown_fields_property());
        for property in self.field_view_properties(context, &names, &fields, ViewSource::Native, "")
        {
            class.add_property(property);
        }
        for function in self.native_field_functions(&fields) {
            class.add_function(function);
        }
        self.add_class_members(&mut class, type_path, names.codec_path());
        let codec: Struct = self.gen_message_codec(context, &fields, &names);
        let ref_struct: Struct = self.gen_message_ref(context, &names, &fields);
        let buf: Class = self.gen_message_buf(context, &names, &fields);
        let builder: Struct = self.gen_message_builder(context, &names, &fields);
        let view: Interface = self
            .gen_fields_view(context, &names, &fields)
            .with_base_type(Self::MESSAGE_VIEW);
        vec![
            class.to_code(),
            self.with_obsolete(codec, is_deprecated).to_code(),
            self.with_obsolete(ref_struct, is_deprecated).to_code(),
            self.with_obsolete(buf, is_deprecated).to_code(),
            self.with_obsolete(builder, is_deprecated).to_code(),
            self.with_obsolete(view, is_deprecated).to_code(),
        ]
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
                let form_ident: String = self.form_field_ident(ident.as_str(), type_ident);
                let tag_number: u16 = field.tag_number().get();
                CSharpField::new(
                    name,
                    ident,
                    form_ident,
                    field.type_tag(),
                    true,
                    tag_number,
                    Docs::of_member(field),
                )
                .with_boxed(field.is_boxed())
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

    /// Generates the codec of a message with the `fields` and the `names`.
    fn gen_message_codec(
        &self,
        context: &CSharpContext,
        fields: &[CSharpField],
        names: &FormNames,
    ) -> Struct {
        let type_path: &str = names.type_path();
        let compare: String = format!(
            "return global::ProtoPacket.Packet.CompareEncoded<{type_path}, {}>(x, y)",
            self.codec_ident(names.type_ident())
        );
        self.ref_codec_struct(type_path, names.type_ident(), names.ref_path())
            .with_property(self.codec_size(None))
            .with_function(self.gen_message_write(context, fields, type_path))
            .with_function(self.gen_message_read(context, fields, type_path))
            .with_function(self.gen_message_validate(context, fields))
            .with_function(self.codec_read_ref(names))
            .with_function(self.codec_compare(type_path).with_semi(compare))
            .with_function(self.fields_are_equal(context, fields, type_path, true))
            .with_function(self.fields_hash(context, fields, type_path, true))
            .with_function(self.fields_write_json(context, fields, type_path, true))
            .with_function(self.gen_message_read_json(context, fields, type_path))
    }
}
