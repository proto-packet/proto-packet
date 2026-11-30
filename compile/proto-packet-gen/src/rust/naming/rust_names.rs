use crate::rust::RustGenerator;
use proto_packet_tree::{ConfigValue, QualifiedNameRef, TypeDec, WithConfig, WithTypeName};

impl RustGenerator {
    //! Rust Names

    /// The config name that names an element in Rust. (ex: `config rust.name = "Vec3";`)
    pub(crate) const NAME_CONFIG: &'static str = "rust.name";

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

    /// Gets the name in Rust of the `type_dec`.
    pub(crate) fn type_dec_rust_name<'a>(&self, type_dec: &'a TypeDec) -> &'a str {
        let type_name: &'a str = type_dec.type_name().value();
        self.rust_name(type_dec, type_name)
    }

    /// Gets the name in Rust of the type with the linked `name`.
    pub(crate) fn named_rust_name<'a>(&'a self, name: QualifiedNameRef<'a>) -> &'a str {
        self.renamed_type(name.value())
            .unwrap_or_else(|| name.type_name().value())
    }
}
