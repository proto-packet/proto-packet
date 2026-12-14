use crate::StructLayout;
use crate::go::packet::gen_message::GoMessageField;
use crate::go::packet::gen_struct::GoStructField;
use crate::go::packet::gen_variant::GoCase;
use crate::go::{GoCode, GoFile};
use proto_packet_tree::{Message, Struct, Variant, WithTypeName};

impl GoFile<'_> {
    //! Forms

    /// Writes the forms of the `structure`: its ref, its buf, its mut, its view mut & its builder.
    ///
    /// # Note
    /// - A struct whose builder would be the struct itself has none.
    pub(super) fn gen_struct_forms(
        &self,
        code: &mut GoCode,
        structure: &Struct,
        type_name: &str,
        encoded: (&StructLayout, &[GoStructField<'_>], &[String]),
    ) {
        let (_, fields, names) = encoded;
        self.gen_struct_ref(code, type_name, encoded);
        self.gen_struct_bufs(code, type_name, fields, names);
        self.gen_struct_view(code, type_name, (fields, names));
        self.gen_struct_view_mut(code, type_name, (fields, names));
        if self.has_builder(structure.type_name()) {
            self.gen_struct_builder(code, type_name, encoded);
        }
    }

    /// Writes the ref, the buf & the builder of the `message`, with the `fields` in tag order.
    ///
    /// # Note
    /// - A message whose builder would be the message itself has none.
    pub(super) fn gen_message_forms(
        &self,
        code: &mut GoCode,
        message: &Message,
        type_name: &str,
        fields: &[GoMessageField<'_>],
    ) {
        self.gen_message_ref(code, type_name, fields);
        self.gen_message_buf(code, type_name, fields);
        self.gen_message_view(code, type_name, fields);
        if self.has_builder(message.type_name()) {
            self.gen_message_builder(code, type_name, fields);
        }
    }

    /// Writes the forms of the `variant`: its ref, its buf & its builder.
    ///
    /// # Note
    /// - A variant whose builder would be the variant itself has none.
    pub(super) fn gen_variant_forms(
        &self,
        code: &mut GoCode,
        variant: &Variant,
        type_name: &str,
        cases: &[GoCase<'_>],
    ) {
        self.gen_variant_ref(code, type_name, cases);
        self.gen_variant_buf(code, type_name, cases);
        self.gen_variant_view(code, type_name, cases);
        if self.has_builder(variant.type_name()) {
            self.gen_variant_builder(code, type_name, cases);
        }
    }
}
