use crate::{BreakingChange, BreakingChecker};
use proto_packet_tree::{QualifiedName, Reserved, TagRange};
use std::num::NonZeroU16;

impl BreakingChecker {
    //! Reserved

    /// Adds each of the `old` reserved items of the type with the `name` that the `new` ones lack.
    ///
    /// # Note
    /// - A range is kept when each of its tag numbers is reserved, so ranges can be split and
    ///   joined.
    pub(crate) fn check_reserved(
        &self,
        name: &QualifiedName,
        old: &Reserved,
        new: &Reserved,
        changes: &mut Vec<BreakingChange>,
    ) {
        for tag_range in old.tag_ranges() {
            if !self.is_range_reserved(*tag_range, new) {
                changes.push(BreakingChange::ReservedTagRemoved {
                    name: name.clone(),
                    tag_range: *tag_range,
                });
            }
        }
        for reserved_name in old.names() {
            if !new.is_name_reserved(reserved_name) {
                changes.push(BreakingChange::ReservedNameRemoved {
                    name: name.clone(),
                    reserved_name: reserved_name.clone(),
                });
            }
        }
    }

    /// Checks if each tag number of the `tag_range` is `reserved`.
    fn is_range_reserved(&self, tag_range: TagRange, reserved: &Reserved) -> bool {
        (tag_range.start().get()..=tag_range.end().get())
            .filter_map(NonZeroU16::new)
            .all(|tag_number: NonZeroU16| reserved.is_tag_reserved(tag_number))
    }
}
