use crate::rust::RustGenerator;
use crate::{escape, is_listed, snake_case};
use proto_packet_tree::TypeDec;

impl RustGenerator {
    //! Constants

    /// The Rust keywords that can be raw identifiers, one on each line.
    const KEYWORDS_RAW: &str = include_str!("keywords_raw.txt");

    /// The Rust keywords that can't be raw identifiers, one on each line.
    const KEYWORDS_NON_RAW: &str = include_str!("keywords_non_raw.txt");

    /// The types and traits of the Rust prelude, one on each line.
    ///
    /// # Note
    /// - The generated code uses them without a path.
    const PRELUDE_TYPES: &str = include_str!("prelude_types.txt");

    /// The names of the functions of the generated types that a getter can't have.
    ///
    /// # Note
    /// - A native message is created through `default`.
    /// - Clippy lints a function named `new` that doesn't return its own type.
    const FUNCTION_NAMES: &[&str] = &[
        "as_bytes",
        "as_message",
        "as_mut",
        "as_ref",
        "as_variant",
        "as_view",
        "decode",
        "decode_from_slice",
        "decode_unchecked",
        "default",
        "encode_to_slice",
        "encode_to_slice_unchecked",
        "encode_to_vec",
        "encoded_len",
        "from_tag_number",
        "into_bytes",
        "new",
        "new_unchecked",
        Self::REMOVE_FIELD,
        Self::REMOVE_UNKNOWN_FIELDS,
        "tag_number",
        "to_buf",
        Self::UNKNOWN_FIELDS_GETTER,
        "validate",
        "validate_nested",
    ];

    /// The names of the trait functions of the generated types that a getter can't have.
    ///
    /// # Note
    /// - They take `self`, so a call on a value finds them before a getter, which takes `&self`.
    /// - A trait function that takes `&self` isn't here, since a getter only hides it from calls.
    const TRAIT_FUNCTION_NAMES: &[&str] = &["clamp", "into", "max", "min", "try_into"];

    /// The name of the constructor.
    pub(crate) const CONSTRUCTOR: &str = "new";

    /// The name of the function of the `From` trait.
    pub(crate) const FROM: &str = "from";
}

impl RustGenerator {
    //! Idents

    /// Gets the Rust identifier of the `name`.
    ///
    /// # Note
    /// - A keyword is a raw identifier, like `r#type`.
    /// - A keyword that can't be raw gets a trailing underscore, like `self_`.
    pub(crate) fn ident(&self, name: &str) -> String {
        if is_listed(Self::KEYWORDS_RAW, name) {
            format!("r#{name}")
        } else {
            escape(name, is_listed(Self::KEYWORDS_NON_RAW, name))
        }
    }

    /// Checks if the `name` is the name of a type or a trait of the Rust prelude.
    pub(crate) fn is_prelude_type(&self, name: &str) -> bool {
        is_listed(Self::PRELUDE_TYPES, name)
    }

    /// Checks if the `name` is the name of a function of the generated types.
    ///
    /// # Note
    /// - The function can be one of a trait that hides a getter.
    pub(crate) fn is_function_name(&self, name: &str) -> bool {
        Self::FUNCTION_NAMES.contains(&name) || Self::TRAIT_FUNCTION_NAMES.contains(&name)
    }

    /// Gets the Rust identifier of the module with the `name`.
    ///
    /// # Note
    /// - The `mod` module gets a trailing underscore, since its file would be a `mod.rs` file.
    pub(crate) fn mod_ident(&self, name: &str) -> String {
        if name == "mod" {
            escape(name, true)
        } else {
            self.ident(name)
        }
    }

    /// Gets the Rust identifier of the module of the type declaration with the `type_name`.
    pub(crate) fn type_dec_mod_ident(&self, type_name: &str) -> String {
        self.mod_ident(snake_case(type_name).as_str())
    }

    /// Gets the Rust identifier of the module of the `type_dec`.
    pub(crate) fn type_dec_mod_ident_of(&self, type_dec: &TypeDec) -> String {
        self.type_dec_mod_ident(Self::LANGUAGE.type_name(type_dec))
    }

    /// Gets the name of the file or folder of the module with the `ident`.
    pub(crate) fn mod_file_name<'a>(&self, ident: &'a str) -> &'a str {
        ident.strip_prefix("r#").unwrap_or(ident)
    }
}

impl RustGenerator {
    //! Case Checks

    /// Checks if the `name` of a type or a case is camel case for the compiler's lint.
    ///
    /// # Note
    /// - A name starts with an uppercase letter and has no underscores.
    /// - Consecutive uppercase letters are rejected so acronym lints are allowed.
    pub(crate) fn is_camel_case(&self, name: &str) -> bool {
        let bytes: &[u8] = name.as_bytes();
        bytes.first().is_some_and(u8::is_ascii_uppercase)
            && !name.contains('_')
            && !bytes
                .windows(2)
                .any(|pair: &[u8]| pair[0].is_ascii_uppercase() && pair[1].is_ascii_uppercase())
    }

    /// Checks if the `name` of a module or a function is snake case for the compiler's lint.
    ///
    /// # Note
    /// - A name starts with a lowercase letter, so only an uppercase letter breaks the lint.
    pub(crate) fn is_snake_case(&self, name: &str) -> bool {
        !name.bytes().any(|c: u8| c.is_ascii_uppercase())
    }
}
