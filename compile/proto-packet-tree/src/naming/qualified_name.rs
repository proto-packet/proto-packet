use crate::{ModNameRef, ModPath, ModPathRef, TypeName, TypeNameRef, WithTypeName};
use custom_string::{ValidationError, custom_string};

custom_string!(
    #[doc = "A type name with an optional mod path. (ex: `the.mod.path.TypeName`)"],
    QualifiedName,
    validate_qualified_name
);

/// Validates the `qualified_name`.
fn validate_qualified_name(qualified_name: &str) -> Result<(), &'static str> {
    let (mod_path, type_name): (Option<&str>, &str) = split(qualified_name);
    if let Some(mod_path) = mod_path {
        ModPath::validate(mod_path).map_err(ValidationError::message)?;
    }
    TypeName::validate(type_name).map_err(ValidationError::message)?;
    Ok(())
}

/// Splits the `qualified_name` into the optional mod path and the type name.
fn split(qualified_name: &str) -> (Option<&str>, &str) {
    match qualified_name.rsplit_once('.') {
        Some((mod_path, type_name)) => (Some(mod_path), type_name),
        None => (None, qualified_name),
    }
}

impl QualifiedName {
    //! Construction

    /// Creates a new qualified name with the `mod_path` and the `type_name`.
    #[must_use]
    pub fn from_parts(mod_path: ModPathRef<'_>, type_name: TypeNameRef<'_>) -> Self {
        Self {
            value: format!("{mod_path}.{type_name}"),
        }
    }
}

impl From<TypeName> for QualifiedName {
    fn from(type_name: TypeName) -> Self {
        Self {
            value: String::from(type_name),
        }
    }
}

impl From<TypeNameRef<'_>> for QualifiedName {
    fn from(type_name: TypeNameRef<'_>) -> Self {
        Self {
            value: type_name.value().to_string(),
        }
    }
}

impl<'a> From<TypeNameRef<'a>> for QualifiedNameRef<'a> {
    fn from(type_name: TypeNameRef<'a>) -> Self {
        // SAFETY: Every valid `TypeName` is an unqualified `QualifiedName`.
        unsafe { Self::new_unchecked(type_name.value()) }
    }
}

impl QualifiedName {
    //! Mounts

    /// Gets the name in a dependency that is mounted on the `mount`.
    ///
    /// Returns `None` when the name has no mod path.
    #[must_use]
    pub fn to_mounted(&self, mount: ModNameRef<'_>) -> Option<Self> {
        self.mod_path()?;
        Some(Self {
            value: format!("{mount}.{self}"),
        })
    }
}

impl QualifiedName {
    //! Properties

    /// Gets the mod path.
    #[must_use]
    pub fn mod_path(&self) -> Option<ModPathRef<'_>> {
        self.to_ref().mod_path()
    }
}

impl<'a> QualifiedNameRef<'a> {
    //! Properties

    /// Gets the mod path.
    #[must_use]
    pub fn mod_path(self) -> Option<ModPathRef<'a>> {
        let (mod_path, _): (Option<&str>, &str) = split(self.value);
        mod_path.map(|mod_path: &str| {
            // SAFETY: `QualifiedName` validates its prefix before the last `.` as a `ModPath`.
            unsafe { ModPathRef::new_unchecked(mod_path) }
        })
    }

    /// Gets the type name.
    #[must_use]
    pub fn type_name(self) -> TypeNameRef<'a> {
        let (_, type_name): (Option<&str>, &str) = split(self.value);
        // SAFETY: `QualifiedName` validates its suffix after the last `.` as a `TypeName`.
        unsafe { TypeNameRef::new_unchecked(type_name) }
    }
}

impl WithTypeName for QualifiedName {
    fn type_name(&self) -> TypeNameRef<'_> {
        self.to_ref().type_name()
    }
}

impl WithTypeName for QualifiedNameRef<'_> {
    fn type_name(&self) -> TypeNameRef<'_> {
        QualifiedNameRef::type_name(*self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ModName;

    #[test]
    fn to_mounted_requires_mod_path() {
        let mount: ModName = ModName::new("core").unwrap();
        let qualified: QualifiedName = QualifiedName::new("money.Amount").unwrap();
        let unqualified: QualifiedName = QualifiedName::new("Amount").unwrap();

        assert_eq!(
            qualified.to_mounted(mount.to_ref()),
            Some(QualifiedName::new("core.money.Amount").unwrap())
        );
        assert_eq!(unqualified.to_mounted(mount.to_ref()), None);
    }

    #[test]
    fn from_type_name_conversions() {
        let name: TypeName = TypeName::new("Amount").unwrap();
        let qualified_ref: QualifiedNameRef<'_> = QualifiedNameRef::from(name.to_ref());
        assert_eq!(qualified_ref, "Amount");
        assert_eq!(qualified_ref.mod_path(), None);
        assert_eq!(qualified_ref.type_name(), "Amount");

        let from_ref: QualifiedName = QualifiedName::from(name.to_ref());
        let from_owned: QualifiedName = QualifiedName::from(name);
        assert_eq!(from_ref, from_owned);
        assert_eq!(from_owned, "Amount");
    }

    #[test]
    fn from_parts_mod_path_and_type_name() {
        let mod_path: ModPath = ModPath::new("core.money").unwrap();
        let type_name: TypeName = TypeName::new("Amount").unwrap();
        let qualified: QualifiedName =
            QualifiedName::from_parts(mod_path.to_ref(), type_name.to_ref());
        assert_eq!(qualified, "core.money.Amount");
        assert_eq!(qualified.mod_path(), Some(mod_path.to_ref()));
        assert_eq!(qualified.type_name(), type_name.to_ref());
        assert_eq!(qualified.to_ref().mod_path(), Some(mod_path.to_ref()));
        assert_eq!(qualified.to_ref().type_name(), type_name.to_ref());
        assert_eq!(
            WithTypeName::type_name(&qualified.to_ref()),
            type_name.to_ref()
        );

        let unqualified: QualifiedName = QualifiedName::new("Amount").unwrap();
        assert_eq!(unqualified.mod_path(), None);
        assert_eq!(unqualified.type_name(), type_name.to_ref());
    }
}
