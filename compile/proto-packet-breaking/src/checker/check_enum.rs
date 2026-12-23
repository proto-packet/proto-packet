use crate::{BreakingChange, BreakingChecker};
use proto_packet_tree::{Enum, EnumCase, QualifiedName, WithCaseName};

impl BreakingChecker {
    //! Enums

    /// Adds the breaking changes from the `old` enum with the `name` to the `new` one.
    ///
    /// # Note
    /// - A case is found by its name, since a value is a case and the tag number is how it's
    ///   stored.
    /// - A case with a new name for its tag number is renamed, not removed.
    pub(crate) fn check_enum(
        &self,
        name: &QualifiedName,
        old: &Enum,
        new: &Enum,
        changes: &mut Vec<BreakingChange>,
    ) {
        for case in old.cases() {
            match new.case_with_name(case.case_name().value()) {
                Some(new_case) => self.check_enum_case(name, case, new_case, changes),
                None => match new.case_with_tag_number(case.tag_number()) {
                    Some(new_case)
                        if old.case_with_name(new_case.case_name().value()).is_none() =>
                    {
                        self.check_case_name(name, case, new_case, changes);
                    }
                    _ => changes.push(BreakingChange::CaseRemoved {
                        name: name.clone(),
                        case_name: case.case_name().into_owned(),
                        tag_number: case.tag_number(),
                    }),
                },
            }
        }
    }

    /// Adds the breaking change of the `old` case of the enum with the `name` and its `new` case.
    fn check_enum_case(
        &self,
        name: &QualifiedName,
        old: &EnumCase,
        new: &EnumCase,
        changes: &mut Vec<BreakingChange>,
    ) {
        if new.tag_number() != old.tag_number() {
            changes.push(BreakingChange::CaseTagChanged {
                name: name.clone(),
                case_name: old.case_name().into_owned(),
                old: old.tag_number(),
                new: new.tag_number(),
            });
        }
    }
}
