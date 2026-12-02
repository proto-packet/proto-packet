use crate::{BreakingChange, BreakingChecker};
use proto_packet_tree::{
    Message, MessageField, QualifiedName, WithFieldName, WithReserved, WithTypeTag,
};

impl BreakingChecker {
    //! Messages

    /// Adds the breaking changes from the `old` message with the `name` to the `new` one.
    ///
    /// # Note
    /// - A field is found by its tag number, which is in the data.
    /// - A field that is removed isn't breaking when its tag number is reserved.
    pub(crate) fn check_message(
        &self,
        name: &QualifiedName,
        old: &Message,
        new: &Message,
        changes: &mut Vec<BreakingChange>,
    ) {
        for field in old.fields() {
            match new.field_with_tag_number(field.tag_number()) {
                Some(new_field) => self.check_message_field(name, field, new_field, changes),
                None if new.reserved().is_tag_reserved(field.tag_number()) => {}
                None => changes.push(BreakingChange::TagNotReserved {
                    name: name.clone(),
                    field_name: field.field_name().into_owned(),
                    tag_number: field.tag_number(),
                }),
            }
        }
    }

    /// Adds the breaking change of the `old` field of the message with the `name` & its `new` one.
    fn check_message_field(
        &self,
        name: &QualifiedName,
        old: &MessageField,
        new: &MessageField,
        changes: &mut Vec<BreakingChange>,
    ) {
        if new.type_tag() != old.type_tag() {
            changes.push(BreakingChange::FieldTypeChanged {
                name: name.clone(),
                field_name: new.field_name().into_owned(),
                tag_number: old.tag_number(),
            });
        } else if self.is_renames_breaking() && new.field_name() != old.field_name() {
            changes.push(BreakingChange::FieldRenamed {
                name: name.clone(),
                old: old.field_name().into_owned(),
                new: new.field_name().into_owned(),
            });
        }
    }
}
