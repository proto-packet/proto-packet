use proto_packet_tree::{Message, MessageField};
use std::num::NonZeroU16;

/// Gets the index of each field of the `message`, in the order of their tag numbers.
pub(crate) fn message_tag_order(message: &Message) -> Vec<usize> {
    tag_order(message.fields(), MessageField::tag_number)
}

/// Gets the index of each of the `members`, in the order of their tag numbers.
fn tag_order<T>(members: &[T], tag_number: fn(&T) -> NonZeroU16) -> Vec<usize> {
    let mut order: Vec<usize> = (0..members.len()).collect();
    order.sort_by_key(|index: &usize| tag_number(&members[*index]));
    order
}
