use crate::{BreakingChange, BreakingChecker};
use proto_packet_tree::{QualifiedName, Struct, StructField, WithTypeTag};

impl BreakingChecker {
    //! Structs

    /// Adds the breaking changes from the `old` struct with the `name` to the `new` one.
    ///
    /// # Note
    /// - A struct that changes its layout breaks its data, so its names aren't checked too.
    /// - The structs have the same layout otherwise, so their fields are matched by their places.
    pub(crate) fn check_struct(
        &self,
        name: &QualifiedName,
        old: &Struct,
        new: &Struct,
        changes: &mut Vec<BreakingChange>,
    ) {
        if !self.is_same_layout(old, new) {
            changes.push(BreakingChange::StructChanged { name: name.clone() });
            return;
        }
        for (old, new) in old.fields().iter().zip(new.fields()) {
            self.check_field_name(name, old, new, changes);
        }
    }

    /// Checks if the `old` struct and the `new` one have the same layout.
    ///
    /// # Note
    /// - The layout is the types of the fields in their order, since a field is found by its place.
    /// - A `box` only changes how a native struct holds a field, so it isn't compared.
    fn is_same_layout(&self, old: &Struct, new: &Struct) -> bool {
        old.fields().len() == new.fields().len()
            && old
                .fields()
                .iter()
                .zip(new.fields())
                .all(|(old, new): (&StructField, &StructField)| old.type_tag() == new.type_tag())
    }
}
