use std::collections::BTreeSet;

/// The contents of a `mod.rs` file.
#[must_use]
#[derive(Clone, Debug, Default)]
pub(crate) struct ModFile {
    type_dec_mods: BTreeSet<String>,
    child_mods: BTreeSet<String>,
}

impl ModFile {
    //! Properties

    /// Gets the modules of the type declaration files, which are private & re-exported.
    pub(crate) fn type_dec_mods(&self) -> &BTreeSet<String> {
        &self.type_dec_mods
    }

    /// Gets the child modules, which are public.
    pub(crate) fn child_mods(&self) -> &BTreeSet<String> {
        &self.child_mods
    }
}

impl ModFile {
    //! Add

    /// Adds the module of a type declaration file.
    pub(crate) fn add_type_dec_mod(&mut self, ident: String) {
        self.type_dec_mods.insert(ident);
    }

    /// Adds the child module.
    pub(crate) fn add_child_mod(&mut self, ident: String) {
        self.child_mods.insert(ident);
    }
}
