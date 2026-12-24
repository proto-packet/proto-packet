use crate::python::PythonGenerator;
use crate::{escape, snake_case};

impl PythonGenerator {
    //! Constants

    /// The Python keywords.
    ///
    /// # Note
    /// - A soft keyword is a valid name, so it isn't here. (ex: `match` or `type`)
    pub(crate) const KEYWORDS: &[&str] = &[
        "False", "None", "True", "and", "as", "assert", "async", "await", "break", "class",
        "continue", "def", "del", "elif", "else", "except", "finally", "for", "from", "global",
        "if", "import", "in", "is", "lambda", "nonlocal", "not", "or", "pass", "raise", "return",
        "try", "while", "with", "yield",
    ];

    /// The names a field can't have, since its class or its annotations use them.
    ///
    /// # Note
    /// - A field would hide a method of the generated types. (ex: `encode`)
    /// - A field would hide a type or a module the annotations after it use. (ex: `int`)
    /// - A field would hide the decorator of the getters of the forms after it. (`property`)
    const RESERVED_FIELDS: &[&str] = &[
        "bool",
        "bytes",
        "dataclasses",
        "decimal",
        "decode",
        "encode",
        "enum",
        "float",
        "from_json",
        "frozenset",
        "int",
        "memoryview",
        "pp",
        "pps",
        "property",
        "str",
        "struct",
        "to_json",
        "tuple",
        "uuid",
    ];

    /// The names a field of a message can't have, besides the [Self::RESERVED_FIELDS].
    ///
    /// # Note
    /// - A field would hide a member that only a message or its forms have. (ex: `get_field`)
    const RESERVED_MESSAGE_FIELDS: &[&str] = &[
        "get_field",
        "remove_field",
        "remove_unknown_fields",
        Self::UNKNOWN_FIELDS,
        "without_field",
        "without_unknown_fields",
    ];

    /// The names a call can't have, since the class of its service or its client uses them.
    ///
    /// # Note
    /// - A method would hide a type or a module the annotations and decorators after it use.
    /// - A method of the client would hide its transport. (`transport`)
    const RESERVED_CALLS: &[&str] = &[
        "abc",
        "bool",
        "bytes",
        "decimal",
        "float",
        "frozenset",
        "int",
        "pp",
        "str",
        "transport",
        "tuple",
        "uuid",
    ];

    /// The name of the field of a message with its unknown fields.
    pub(crate) const UNKNOWN_FIELDS: &str = "unknown_fields";

    /// The name of the case of a variant with a tag number it doesn't know.
    pub(crate) const UNRECOGNIZED: &str = "Unrecognized";

    /// The forms of a struct, as the ends of the names of their classes. (ex: `PointRef`)
    pub(crate) const STRUCT_FORMS: &[&str] = &["View", "ViewMut", "Ref", "Mut", "Buf"];

    /// The forms of a message and a variant, as the ends of the names of their classes.
    pub(crate) const FORMS: &[&str] = &["View", "Ref", "Buf"];
}

impl PythonGenerator {
    //! Idents

    /// Gets the Python identifier of the `name`, with a trailing `_` if it is a keyword.
    pub(crate) fn ident(&self, name: &str) -> String {
        escape(name, Self::KEYWORDS.contains(&name))
    }

    /// Gets the Python identifier of the field with the `name` in Python.
    ///
    /// # Note
    /// - The name is in snake case, and gets a trailing `_` if it is a keyword or reserved.
    /// - More names are reserved for a field of a message, with `is_message`.
    pub(crate) fn field_ident(&self, name: &str, is_message: bool) -> String {
        let name: String = snake_case(name);
        let is_reserved: bool = Self::KEYWORDS.contains(&name.as_str())
            || Self::RESERVED_FIELDS.contains(&name.as_str())
            || (is_message && Self::RESERVED_MESSAGE_FIELDS.contains(&name.as_str()));
        escape(name.as_str(), is_reserved)
    }

    /// Gets the Python identifier of the method of the call with the `name` in Python.
    ///
    /// # Note
    /// - The name is in snake case, and gets a trailing `_` if it is a keyword or reserved.
    pub(crate) fn call_ident(&self, name: &str) -> String {
        let name: String = snake_case(name);
        let is_reserved: bool = Self::KEYWORDS.contains(&name.as_str())
            || Self::RESERVED_CALLS.contains(&name.as_str());
        escape(name.as_str(), is_reserved)
    }

    /// Gets the Python identifier of the property of the sub-service with the `name` in Python.
    ///
    /// # Note
    /// - A property would hide the decorator of the properties after it. (`property`)
    pub(crate) fn sub_service_ident(&self, name: &str) -> String {
        let ident: String = self.call_ident(name);
        escape(ident.as_str(), ident == "property")
    }
}
