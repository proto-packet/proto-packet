use crate::rust::RustGenerator;
use code_gen::{Block, WithStatements};

impl RustGenerator {
    //! Serde Impls

    /// Adds the impls of `Serialize`, `Deserialize` and the `Serial` trait of the runtime.
    ///
    /// # Note
    /// - The `serialize` and the `deserialize` are the bodies of their functions.
    /// - A type that `is_text_key` is the key of a map in a text format.
    pub(crate) fn add_serde_impls(
        &self,
        block: &mut Block,
        type_ident: &str,
        serialize: &str,
        deserialize: &str,
        is_text_key: bool,
    ) {
        block.add_empty_line();
        block.add_literal(self.gen_serialize_impl(type_ident, serialize));
        block.add_empty_line();
        block.add_literal(self.gen_deserialize_impl(type_ident, deserialize));
        block.add_empty_line();
        block.add_literal(self.gen_serial_impl(type_ident, is_text_key));
    }

    /// Gets the `#[cfg(feature = "...")]` prefix for serde items, or an empty string.
    fn serde_cfg_prefix(&self) -> String {
        match self.serde_feature() {
            Some(feature) => format!("#[cfg(feature = \"{feature}\")]\n"),
            None => String::new(),
        }
    }

    /// Generates the `Serialize` impl of the type with the `type_ident`.
    fn gen_serialize_impl(&self, type_ident: &str, serialize: &str) -> String {
        format!(
            "{}impl {1}::Serialize for {type_ident} {{ fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error> where S: {1}::Serializer, {{ {serialize} }} }}",
            self.serde_cfg_prefix(),
            Self::SERDE
        )
    }

    /// Generates the `Deserialize` impl of the type with the `type_ident`.
    fn gen_deserialize_impl(&self, type_ident: &str, deserialize: &str) -> String {
        format!(
            "{}impl<'de> {1}::Deserialize<'de> for {type_ident} {{ fn deserialize<D>(deserializer: D) -> Result<Self, D::Error> where D: {1}::Deserializer<'de>, {{ {deserialize} }} }}",
            self.serde_cfg_prefix(),
            Self::SERDE
        )
    }

    /// Generates the `Serial` impl of the type with the `type_ident`.
    ///
    /// # Note
    /// - The impl calls the serde impls.
    /// - The type is then an element of a list, an array, a map or an optional value of serde.
    fn gen_serial_impl(&self, type_ident: &str, is_text_key: bool) -> String {
        let constant: &str = if is_text_key {
            "const IS_TEXT_KEY: bool = true;\n\n"
        } else {
            ""
        };
        format!(
            "{}impl {2}::Serial for {type_ident} {{ {constant}fn serialize_serial<S>(&self, serializer: S) -> Result<S::Ok, S::Error> where S: {1}::Serializer, {{ {1}::Serialize::serialize(self, serializer) }}\n\nfn deserialize_serial<'de, D>(deserializer: D) -> Result<Self, D::Error> where D: {1}::Deserializer<'de>, {{ <Self as {1}::Deserialize<'de>>::deserialize(deserializer) }} }}",
            self.serde_cfg_prefix(),
            Self::SERDE,
            Self::SERIAL
        )
    }
}

impl RustGenerator {
    //! Serde Visitors

    /// Generates the private serde visitor of the type with the `type_ident` and the `name`.
    pub(crate) fn gen_serde_visitor(
        &self,
        type_ident: &str,
        name: &str,
        functions: &[String],
    ) -> String {
        let cfg: String = self.serde_cfg_prefix();
        format!(
            "/// The serde visitor of a [{type_ident}].\n{cfg}#[must_use]\n#[derive(Copy, Clone, Debug)]\nstruct {type_ident}Visitor;\n\n{cfg}impl<'de> {0}::de::Visitor<'de> for {type_ident}Visitor {{ type Value = {type_ident};\n\nfn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {{ f.write_str(\"a `{name}`\") }}\n\n{1} }}",
            Self::SERDE,
            functions.join("\n\n")
        )
    }

    /// Gets the path of the type with the `type_ident` in the functions of its visitor.
    ///
    /// # Note
    /// - A visit function has a generic param, which hides a type with its name. (ex: `A`)
    /// - So the type is named by its path from the module above.
    pub(crate) fn serde_value_path(&self, type_ident: &str) -> String {
        format!("super::{type_ident}")
    }

    /// Generates the `visit_map` function of a visitor, with its `body`.
    pub(crate) fn gen_visit_map(&self, body: &str) -> String {
        format!(
            "fn visit_map<A>(self, mut map: A) -> Result<Self::Value, A::Error> where A: {}::de::MapAccess<'de>, {{ {body} }}",
            Self::SERDE
        )
    }

    /// Generates the `visit_str` function of a visitor, with its `body` of the `text`.
    pub(crate) fn gen_visit_str(&self, body: &str) -> String {
        format!(
            "fn visit_str<E>(self, text: &str) -> Result<Self::Value, E> where E: {}::de::Error, {{ {body} }}",
            Self::SERDE
        )
    }
}

impl RustGenerator {
    //! Serde Values

    /// Gets the expression of the next value of a map of a field, as an `Option` of its `base`.
    ///
    /// # Note
    /// - An optional field whose base type isn't optional is absent when it is `null`.
    /// - A field whose base type is optional is present when it is `null`, with no value.
    pub(crate) fn serde_field_value(
        &self,
        base: &str,
        is_optional: bool,
        is_base_optional: bool,
    ) -> String {
        if is_optional && !is_base_optional {
            format!(
                "{}::next_value::<Option<{base}>, _>(&mut map)?",
                Self::SUPPORT
            )
        } else {
            format!(
                "Some({}::next_value::<{base}, _>(&mut map)?)",
                Self::SUPPORT
            )
        }
    }

    /// Gets the expression of the next value of a map as the encoded bytes of a value.
    ///
    /// # Note
    /// - The value is of the `value_type`, in a `Box` if it `is_boxed`.
    pub(crate) fn serde_encoded_value(&self, value_type: &str, is_boxed: bool) -> String {
        let function: &str = if is_boxed {
            "next_encoded_boxed_value"
        } else {
            "next_encoded_value"
        };
        format!(
            "{}::{function}::<{value_type}, _>(&mut map)?",
            Self::SUPPORT
        )
    }
}
