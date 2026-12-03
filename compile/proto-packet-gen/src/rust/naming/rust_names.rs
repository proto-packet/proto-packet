use crate::rust::RustGenerator;
use proto_packet_tree::{ConfigValue, QualifiedNameRef, TypeDec, WithConfig, WithTypeName};

impl RustGenerator {
    //! Constants

    /// The config name that names an element in Rust. (ex: `config rust.name = "Vec3";`)
    pub(crate) const NAME_CONFIG: &'static str = "rust.name";
}

impl RustGenerator {
    //! Rust Names

    /// Gets the name in Rust of the `element` with the `name`.
    ///
    /// # Note
    /// - The `rust.name` config replaces the `name`.
    pub(crate) fn rust_name<'a, E>(&self, element: &'a E, name: &'a str) -> &'a str
    where
        E: WithConfig,
    {
        element
            .config()
            .value_with_name(Self::NAME_CONFIG)
            .and_then(ConfigValue::as_str)
            .unwrap_or(name)
    }

    /// Gets the name in Rust of the type declaration `type_dec`.
    pub(crate) fn type_rust_name<'a, T>(&self, type_dec: &'a T) -> &'a str
    where
        T: WithConfig + WithTypeName,
    {
        self.rust_name(type_dec, type_dec.type_name().value())
    }

    /// Gets the Rust identifier of the module of the `type_dec`.
    pub(crate) fn type_dec_mod_ident_of(&self, type_dec: &TypeDec) -> String {
        self.type_dec_mod_ident(self.type_rust_name(type_dec))
    }

    /// Gets the name in Rust of the type with the linked `name`.
    pub(crate) fn named_rust_name<'a>(&'a self, name: QualifiedNameRef<'a>) -> &'a str {
        self.renamed_type(name.value())
            .unwrap_or_else(|| name.type_name().value())
    }
}
