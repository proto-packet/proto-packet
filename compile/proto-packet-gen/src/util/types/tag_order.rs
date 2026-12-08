use proto_packet_tree::{Enum, EnumCase, Message, MessageField, Variant, VariantCase};
use std::num::NonZeroU16;

/// Gets the index of each field of the `message`, in the order of their tag numbers.
pub(crate) fn message_tag_order(message: &Message) -> Vec<usize> {
    tag_order(message.fields(), MessageField::tag_number)
}

/// Gets the index of each case of the `variant`, in the order of their tag numbers.
pub(crate) fn variant_tag_order(variant: &Variant) -> Vec<usize> {
    tag_order(variant.cases(), VariantCase::tag_number)
}

/// Gets the index of each case of the `enumeration`, in the order of their tag numbers.
pub(crate) fn enum_tag_order(enumeration: &Enum) -> Vec<usize> {
    tag_order(enumeration.cases(), EnumCase::tag_number)
}

/// Gets the index of each of the `members`, in the order of their tag numbers.
fn tag_order<T>(members: &[T], tag_number: fn(&T) -> NonZeroU16) -> Vec<usize> {
    let mut order: Vec<usize> = (0..members.len()).collect();
    order.sort_by_key(|index: &usize| tag_number(&members[*index]));
    order
}
