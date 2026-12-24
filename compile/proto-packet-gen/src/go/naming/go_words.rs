/// The keywords of Go.
pub(crate) const GO_KEYWORDS: &[&str] = &[
    "break",
    "case",
    "chan",
    "const",
    "continue",
    "default",
    "defer",
    "else",
    "fallthrough",
    "for",
    "func",
    "go",
    "goto",
    "if",
    "import",
    "interface",
    "map",
    "package",
    "range",
    "return",
    "select",
    "struct",
    "switch",
    "type",
    "var",
];

/// The predeclared identifiers of Go, which an import would hide.
pub(crate) const GO_PREDECLARED: &[&str] = &[
    "any",
    "append",
    "bool",
    "byte",
    "cap",
    "clear",
    "close",
    "comparable",
    "complex",
    "complex64",
    "complex128",
    "copy",
    "delete",
    "error",
    "false",
    "float32",
    "float64",
    "imag",
    "int",
    "int8",
    "int16",
    "int32",
    "int64",
    "iota",
    "len",
    "make",
    "max",
    "min",
    "new",
    "nil",
    "panic",
    "print",
    "println",
    "real",
    "recover",
    "rune",
    "string",
    "true",
    "uint",
    "uint8",
    "uint16",
    "uint32",
    "uint64",
    "uintptr",
];

/// The folder and package names the Go tool treats as special, which a package can't have.
///
/// # Note
/// - A `main` package is a program, which can't be imported.
pub(crate) const GO_SPECIAL_FOLDERS: &[&str] = &["internal", "main", "testdata", "vendor"];

/// The names of the variables of the generated functions, which an import can't have.
///
/// # Note
/// - A temporary variable ends with a digit, so an import that ends with one is escaped too.
pub(crate) const GO_LOCALS: &[&str] = &[
    "a", "b", "c", "call", "count", "ctx", "data", "dst", "e", "edited", "err", "field", "format",
    "i", "j", "k", "key", "known", "levels", "m", "n", "name", "o", "ok", "r", "req", "request",
    "resp", "s", "seen", "set", "start", "tag", "tags", "text", "v", "value", "w",
];

/// The methods of a generated struct, which a field can't be named.
pub(crate) const GO_STRUCT_METHODS: &[&str] = &[
    "AppendBinary",
    "Compare",
    "DecodeJSON",
    "DecodePacket",
    "EncodeJSON",
    "EncodePacket",
    "MarshalBinary",
    "MarshalJSON",
    "PacketFields",
    "UnmarshalBinary",
    "UnmarshalJSON",
];

/// The methods of the ref of a struct, which a getter can't be named.
pub(crate) const GO_STRUCT_REF_METHODS: &[&str] = &[
    "AppendBinary",
    "Buf",
    "Decode",
    "MarshalBinary",
    "Validate",
    "View",
];

/// The methods of the ref of a message, which a getter can't be named.
pub(crate) const GO_MESSAGE_REF_METHODS: &[&str] = &[
    "AppendBinary",
    "Buf",
    "Decode",
    "MarshalBinary",
    "UnknownFields",
    "Validate",
    "View",
];

/// The methods of the ref of a variant, which a getter can't be named.
pub(crate) const GO_VARIANT_REF_METHODS: &[&str] = &[
    "AppendBinary",
    "Buf",
    "Decode",
    "MarshalBinary",
    "Tag",
    "Validate",
    "Value",
    "View",
];

/// The methods and the field of unknown fields of a generated message, which a field can't be
/// named.
pub(crate) const GO_MESSAGE_MEMBERS: &[&str] = &[
    "AppendBinary",
    "DecodeJSON",
    "DecodePacket",
    "EncodeJSON",
    "EncodePacket",
    "MarshalBinary",
    "MarshalJSON",
    "PacketFields",
    "UnknownFields",
    "UnmarshalBinary",
    "UnmarshalJSON",
];
