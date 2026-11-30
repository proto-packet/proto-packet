use crate::ModNameRef;
use crate::naming::validate_dotted_name;
use custom_string::custom_string;

custom_string!(
    #[doc = "A module path. (ex: `the.mod.path`)"],
    ModPath,
    validate_mod_path
);

/// Validates the `mod_path`.
fn validate_mod_path(mod_path: &str) -> Result<(), &'static str> {
    validate_dotted_name(
        mod_path,
        "mod paths cannot be empty",
        "mod names must start with a lowercase letter",
    )
}

impl ModPath {
    //! Properties

    /// Gets the mod names.
    pub fn mod_names(&self) -> impl Iterator<Item = ModNameRef<'_>> {
        self.to_ref().mod_names()
    }
}

impl<'a> ModPathRef<'a> {
    //! Properties

    /// Gets the mod names.
    pub fn mod_names(self) -> impl Iterator<Item = ModNameRef<'a>> {
        self.value
            .split('.')
            .map(|mod_name: &str| unsafe { ModNameRef::new_unchecked(mod_name) })
    }
}
