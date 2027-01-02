use crate::naming::validate_dotted_name;
use crate::{ModName, ModNameRef};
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

impl From<ModName> for ModPath {
    fn from(mod_name: ModName) -> Self {
        Self {
            value: String::from(mod_name),
        }
    }
}

impl From<ModNameRef<'_>> for ModPath {
    fn from(mod_name: ModNameRef<'_>) -> Self {
        Self {
            value: mod_name.value().to_string(),
        }
    }
}

impl<'a> From<ModNameRef<'a>> for ModPathRef<'a> {
    fn from(mod_name: ModNameRef<'a>) -> Self {
        // SAFETY: Every valid `ModName` is a single-part `ModPath`.
        unsafe { Self::new_unchecked(mod_name.value()) }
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

impl ModPath {
    //! Properties

    /// Gets the first mod name.
    #[must_use]
    pub fn first(&self) -> ModNameRef<'_> {
        self.to_ref().first()
    }

    /// Splits the first mod name from the remaining mod path.
    #[must_use]
    pub fn split_first(&self) -> (ModNameRef<'_>, Option<ModPathRef<'_>>) {
        self.to_ref().split_first()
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
        self.split_first().0
    }

    /// Splits the first mod name from the remaining mod path.
    #[must_use]
    pub fn split_first(self) -> (ModNameRef<'a>, Option<ModPathRef<'a>>) {
        match self.value.split_once('.') {
            Some((first, rest)) => (
                // SAFETY: Each dot-separated part of a `ModPath` is validated as a `ModName`.
                unsafe { ModNameRef::new_unchecked(first) },
                // SAFETY: Removing the leading `ModName.` leaves a non-empty valid `ModPath`.
                Some(unsafe { Self::new_unchecked(rest) }),
            ),
            None => (
                // SAFETY: A single-part `ModPath` is a valid `ModName`.
                unsafe { ModNameRef::new_unchecked(self.value) },
                None,
            ),
        }
    }

    /// Gets the mod names.
    pub fn mod_names(self) -> impl DoubleEndedIterator<Item = ModNameRef<'a>> {
        self.value.split('.').map(|mod_name: &str| {
            // SAFETY: Each dot-separated part of a `ModPath` is validated as a `ModName`.
            unsafe { ModNameRef::new_unchecked(mod_name) }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn first_split_first_and_reverse_mod_names() {
        let single: ModPath = ModPath::new("core").unwrap();
        assert_eq!(single.first(), "core");
        assert_eq!(
            single.split_first(),
            (ModNameRef::new("core").unwrap(), None)
        );

        let nested: ModPath = ModPath::new("core.money.usd").unwrap();
        assert_eq!(nested.first(), "core");
        assert_eq!(
            nested.split_first(),
            (
                ModNameRef::new("core").unwrap(),
                Some(ModPathRef::new("money.usd").unwrap()),
            )
        );
        let reversed: Vec<&str> = nested
            .mod_names()
            .rev()
            .map(|name: ModNameRef<'_>| name.value())
            .collect();
        assert_eq!(reversed, vec!["usd", "money", "core"]);
    }

    #[test]
    fn from_mod_name_conversions() {
        let name: ModName = ModName::new("core").unwrap();
        let path_ref: ModPathRef<'_> = ModPathRef::from(name.to_ref());
        assert_eq!(path_ref, "core");

        let from_ref: ModPath = ModPath::from(name.to_ref());
        let from_owned: ModPath = ModPath::from(name);
        assert_eq!(from_ref, from_owned);
        assert_eq!(from_owned, "core");
    }

    #[test]
    fn mod_names_and_to_mounted() {
        let mount: ModName = ModName::new("dep").unwrap();
        let single: ModPath = ModPath::new("money").unwrap();
        let nested: ModPath = ModPath::new("money.usd").unwrap();

        let forward: Vec<&str> = nested
            .mod_names()
            .map(|name: ModNameRef<'_>| name.value())
            .collect();
        assert_eq!(forward, vec!["money", "usd"]);
        assert_eq!(single.to_mounted(mount.to_ref()), "dep.money");
        assert_eq!(nested.to_mounted(mount.to_ref()), "dep.money.usd");
    }
}
