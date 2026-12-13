use std::collections::BTreeSet;

/// The contents of a `mod.rs` file.
#[must_use]
#[derive(Clone, Debug, Default)]
pub(crate) struct ModFile {
    type_dec_mods: BTreeSet<String>,
    deprecated_type_dec_mods: BTreeSet<String>,
    child_mods: BTreeSet<String>,
}

impl ModFile {
    //! Properties

    /// Gets the private, re-exported modules of the type declaration files.
    pub(crate) fn type_dec_mods(&self) -> &BTreeSet<String> {
        &self.type_dec_mods
    }

    /// Checks if the re-exported module with the `ident` belongs to a deprecated type declaration.
    pub(crate) fn is_deprecated_type_dec_mod(&self, ident: &str) -> bool {
        self.deprecated_type_dec_mods.contains(ident)
    }

    /// Gets the public child modules.
    pub(crate) fn child_mods(&self) -> &BTreeSet<String> {
        &self.child_mods
    }
}

impl ModFile {
    //! Add

    /// Adds the module of a type declaration file.
    pub(crate) fn add_type_dec_mod(&mut self, ident: String, is_deprecated: bool) {
        if is_deprecated {
            self.deprecated_type_dec_mods.insert(ident.clone());
        }
        self.type_dec_mods.insert(ident);
    }

    /// Adds the child module.
    pub(crate) fn add_child_mod(&mut self, ident: String) {
        self.child_mods.insert(ident);
    }
}
