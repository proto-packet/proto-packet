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

impl From<ModNameRef<'_>> for ModPath {
    fn from(mod_name: ModNameRef<'_>) -> Self {
        Self {
            value: mod_name.value().to_string(),
        }
    }
}

impl ModPath {
    //! Mounts

    /// Gets the mod path in a dependency that is mounted on the `mount`. (ex: `core.money`)
    pub fn to_mounted(&self, mount: ModNameRef<'_>) -> Self {
        Self {
            value: format!("{mount}.{self}"),
        }
    }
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
        self.value.split('.').map(|mod_name: &str| {
            // SAFETY: Each dot-separated part of a `ModPath` is validated as a `ModName`.
            unsafe { ModNameRef::new_unchecked(mod_name) }
        })
    }
}
