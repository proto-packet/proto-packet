use crate::BreakingChange;
use proto_packet_tree::{
    LinkedProject, ModPath, QualifiedName, SchemaFile, TypeDec, WithReserved, WithTypeName,
};

/// A checker of the changes from one version of a project to the next.
///
/// # Note
/// - A change is breaking when the data one version writes isn't read the same way by the other.
/// - A type, a message field, a case, a call or a sub-service that is added isn't breaking.
/// - A renamed field or case is breaking unless renames are ignored.
/// - A removed or changed sub-service is ignored with the renames.
/// - A name isn't in the binary data, but it is in the JSON and YAML data and in the generated
///   code.
#[must_use]
#[derive(Copy, Clone, Debug)]
pub struct BreakingChecker {
    is_renames_breaking: bool,
}

impl Default for BreakingChecker {
    fn default() -> Self {
        Self {
            is_renames_breaking: true,
        }
    }
}

impl BreakingChecker {
    //! Renames

    /// Checks if a renamed field or case is a breaking change.
    #[must_use]
    pub const fn is_renames_breaking(&self) -> bool {
        self.is_renames_breaking
    }

    /// Sets if a renamed field or case `is_breaking`.
    pub const fn set_renames_breaking(&mut self, is_breaking: bool) {
        self.is_renames_breaking = is_breaking;
    }

    /// Sets if a renamed field or case `is_breaking`. Returns the checker itself.
    pub const fn with_renames_breaking(mut self, is_breaking: bool) -> Self {
        self.set_renames_breaking(is_breaking);
        self
    }
}

impl BreakingChecker {
    //! Check

    /// Finds the changes from the `old` project to the `new` one that break its data.
    ///
    /// # Note
    /// - The changes are in the order of the types of the `old` project.
    /// - A type is the same type when it has the same mod path and the same name.
    /// - The types of members are compared by their linked names, so a moved type changes them.
    pub fn check(&self, old: &LinkedProject, new: &LinkedProject) -> Vec<BreakingChange> {
        let mut changes: Vec<BreakingChange> = Vec::default();
        for (mod_path, schema_file) in old.schema_files() {
            let new_file: Option<&SchemaFile> = new.schema_file_with_mod_path(mod_path.value());
            for old_type in schema_file.type_decs() {
                self.check_type(mod_path, old_type, new_file, &mut changes);
            }
        }
        changes
    }

    /// Adds the breaking changes of the `old_type` of the schema file with the `mod_path`.
    ///
    /// # Note
    /// - The `new_file` is the schema file with the same mod path in the new project.
    fn check_type(
        &self,
        mod_path: &ModPath,
        old_type: &TypeDec,
        new_file: Option<&SchemaFile>,
        changes: &mut Vec<BreakingChange>,
    ) {
        let name: QualifiedName =
            QualifiedName::from_parts(mod_path.to_ref(), old_type.type_name());
        let new_type: Option<&TypeDec> = new_file.and_then(|new_file: &SchemaFile| {
            new_file.type_dec_with_name(old_type.type_name().value())
        });
        match new_type {
            Some(new_type) => self.check_type_dec(name, old_type, new_type, changes),
            None => changes.push(BreakingChange::TypeRemoved { name }),
        }
    }

    /// Adds the breaking changes from the `old` type declaration with the `name` to the `new` one.
    fn check_type_dec(
        &self,
        name: QualifiedName,
        old: &TypeDec,
        new: &TypeDec,
        changes: &mut Vec<BreakingChange>,
    ) {
        match (old, new) {
            (TypeDec::Struct(old), TypeDec::Struct(new)) => {
                self.check_struct(&name, old, new, changes);
            }
            (TypeDec::Message(old), TypeDec::Message(new)) => {
                self.check_reserved(&name, old.reserved(), new.reserved(), changes);
                self.check_message(&name, old, new, changes);
            }
            (TypeDec::Enum(old), TypeDec::Enum(new)) => {
                self.check_reserved(&name, old.reserved(), new.reserved(), changes);
                self.check_enum(&name, old, new, changes);
            }
            (TypeDec::Variant(old), TypeDec::Variant(new)) => {
                self.check_reserved(&name, old.reserved(), new.reserved(), changes);
                self.check_variant(&name, old, new, changes);
            }
            (TypeDec::Service(old), TypeDec::Service(new)) => {
                self.check_reserved(&name, old.reserved(), new.reserved(), changes);
                self.check_service(&name, old, new, changes);
            }
            _ => changes.push(BreakingChange::TypeKindChanged {
                name,
                old: old.keyword(),
                new: new.keyword(),
            }),
        }
    }
}
