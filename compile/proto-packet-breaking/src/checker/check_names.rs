use crate::{BreakingChange, BreakingChecker};
use proto_packet_tree::{QualifiedName, WithCaseName, WithFieldName};

impl BreakingChecker {
    //! Names

    /// Adds the renamed field of the `old` field of the type with the `name` and its `new` field.
    ///
    /// # Note
    /// - A rename is only breaking when renames are.
    pub(crate) fn check_field_name<F>(
        &self,
        name: &QualifiedName,
        old: &F,
        new: &F,
        changes: &mut Vec<BreakingChange>,
    ) where
        F: WithFieldName,
    {
        if self.is_renames_breaking() && new.field_name() != old.field_name() {
            changes.push(BreakingChange::FieldRenamed {
                name: name.clone(),
                old: old.field_name().into_owned(),
                new: new.field_name().into_owned(),
            });
        }
    }

    /// Adds the renamed case of the `old` case of the type with the `name` and its `new` case.
    pub(crate) fn check_case_name<C>(
        &self,
        name: &QualifiedName,
        old: &C,
        new: &C,
        changes: &mut Vec<BreakingChange>,
    ) where
        C: WithCaseName,
    {
        if self.is_renames_breaking() && new.case_name() != old.case_name() {
            changes.push(BreakingChange::CaseRenamed {
                name: name.clone(),
                old: old.case_name().into_owned(),
                new: new.case_name().into_owned(),
            });
        }
    }
}
