use crate::{BreakingChange, BreakingChecker};
use proto_packet_tree::{QualifiedName, Variant, VariantCase, WithCaseName, WithTypeTag};

impl BreakingChecker {
    //! Variants

    /// Adds the breaking changes from the `old` variant with the `name` to the `new` one.
    ///
    /// # Note
    /// - A case is found by its tag number, which is in the data.
    pub(crate) fn check_variant(
        &self,
        name: &QualifiedName,
        old: &Variant,
        new: &Variant,
        changes: &mut Vec<BreakingChange>,
    ) {
        for case in old.cases() {
            match new.case_with_tag_number(case.tag_number()) {
                Some(new_case) => self.check_variant_case(name, case, new_case, changes),
                None => changes.push(BreakingChange::CaseRemoved {
                    name: name.clone(),
                    case_name: case.case_name().into_owned(),
                    tag_number: case.tag_number(),
                }),
            }
        }
    }

    /// Adds the breaking change of the `old` case of the variant with the `name` & its `new` case.
    fn check_variant_case(
        &self,
        name: &QualifiedName,
        old: &VariantCase,
        new: &VariantCase,
        changes: &mut Vec<BreakingChange>,
    ) {
        if new.type_tag() != old.type_tag() {
            changes.push(BreakingChange::CaseTypeChanged {
                name: name.clone(),
                case_name: new.case_name().into_owned(),
                tag_number: old.tag_number(),
            });
        } else {
            self.check_case_name(name, old, new, changes);
        }
    }

    /// Adds the renamed case of the `old` case of the type with the `name` & its `new` case.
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
