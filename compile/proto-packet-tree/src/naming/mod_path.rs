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
    //! Properties

    /// Gets the first mod name.
    #[must_use]
    pub fn first(&self) -> ModNameRef<'_> {
        self.to_ref().first()
    }

    /// Gets the mod names.
    pub fn mod_names(&self) -> impl DoubleEndedIterator<Item = ModNameRef<'_>> {
        self.to_ref().mod_names()
    }
}

impl<'a> ModPathRef<'a> {
    //! Properties

    /// Gets the first mod name.
    #[must_use]
    pub fn first(self) -> ModNameRef<'a> {
        self.mod_names().next().expect("a mod path has a mod name")
    }

    /// Gets the mod names.
    pub fn mod_names(self) -> impl DoubleEndedIterator<Item = ModNameRef<'a>> {
        self.value
            .split('.')
            .map(|mod_name: &str| unsafe { ModNameRef::new_unchecked(mod_name) })
    }
}

impl ModPath {
    //! Mounts

    /// Gets the mod path in a dependency that is mounted on the `mount`. (ex: `core.money`)
    #[must_use]
    pub fn to_mounted(&self, mount: ModNameRef<'_>) -> Self {
        Self {
            value: format!("{mount}.{self}"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ModName, mod_name, mod_path};

    #[test]
    fn gets_mod_names_from_both_ends() {
        let test_cases: [(&str, &[&str]); 2] = [
            ("core", &["core"]),
            ("core.money.usd", &["core", "money", "usd"]),
        ];
        for (path, expected) in test_cases {
            let path: ModPath = mod_path(path);
            assert_eq!(path.first(), expected[0], "{path}");
            let mut names: Vec<&str> = path
                .mod_names()
                .map(|name: ModNameRef<'_>| name.value())
                .collect();
            assert_eq!(names, expected, "{path}");
            names.reverse();
            let reversed: Vec<&str> = path
                .mod_names()
                .rev()
                .map(|name: ModNameRef<'_>| name.value())
                .collect();
            assert_eq!(reversed, names, "{path}");
        }
    }

    #[test]
    fn mounts_under_the_mod() {
        let mount: ModName = mod_name("dep");
        assert_eq!(mod_path("money").to_mounted(mount.to_ref()), "dep.money");
        assert_eq!(
            mod_path("money.usd").to_mounted(mount.to_ref()),
            "dep.money.usd"
        );
    }
}
