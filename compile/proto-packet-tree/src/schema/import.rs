use crate::{
    ModPathRef, QualifiedName, QualifiedNameRef, TypeName, TypeNameRef, WithQualifiedName,
    WithTypeName,
};

/// An import declaration.
#[must_use]
#[derive(Clone, Eq, PartialEq, Hash, Debug)]
pub struct Import {
    qualified_name: QualifiedName,
    alias: Option<TypeName>,
}

impl Import {
    //! Construction

    /// Creates a new [Import].
    pub fn new(mod_path: ModPathRef<'_>, type_name: TypeNameRef<'_>) -> Self {
        Self {
            qualified_name: QualifiedName::from_parts(mod_path, type_name),
            alias: None,
        }
    }
}

impl Import {
    //! Alias

    /// Gets the alias.
    #[must_use]
    pub fn alias(&self) -> Option<TypeNameRef<'_>> {
        self.alias.as_ref().map(TypeName::to_ref)
    }

    /// Sets the `alias`.
    pub fn set_alias(&mut self, alias: TypeName) {
        self.alias = Some(alias);
    }

    /// Sets the `alias`. Returns the import itself.
    pub fn with_alias(mut self, alias: TypeName) -> Self {
        self.set_alias(alias);
        self
    }
}

impl WithQualifiedName for Import {
    fn qualified_name(&self) -> QualifiedNameRef<'_> {
        self.qualified_name.to_ref()
    }
}

impl WithTypeName for Import {
    fn type_name(&self) -> TypeNameRef<'_> {
        match &self.alias {
            Some(alias) => alias.to_ref(),
            None => self.qualified_name.to_ref().type_name(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ModPath;

    #[test]
    fn import_type_name_and_alias() {
        let mod_path: ModPath = ModPath::new("core.money").unwrap();
        let amount: TypeName = TypeName::new("Amount").unwrap();
        let import: Import = Import::new(mod_path.to_ref(), amount.to_ref());
        assert_eq!(import.qualified_name(), "core.money.Amount");
        assert_eq!(import.alias(), None);
        assert_eq!(import.type_name(), "Amount");

        let aliased: Import = import.with_alias(TypeName::new("Price").unwrap());
        assert_eq!(aliased.qualified_name(), "core.money.Amount");
        assert_eq!(aliased.alias(), Some(TypeNameRef::new("Price").unwrap()));
        assert_eq!(aliased.type_name(), "Price");
    }
}
