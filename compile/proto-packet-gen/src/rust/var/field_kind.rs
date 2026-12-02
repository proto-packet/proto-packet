/// The kind of the type of a field, by how the generated code holds it.
#[must_use]
#[derive(Clone, Eq, PartialEq, Hash, Debug)]
pub(crate) enum FieldKind {
    /// A `Copy` value that is read & written whole. (ex: `u32`)
    Value,

    /// A string.
    String,

    /// An enum, as a `Copy` value stored as its tag number.
    Enum,

    /// A struct, a message or a variant, with a ref & a view of its own.
    TypeDec {
        /// The Rust path of the native type.
        path: String,

        /// The Rust path of the ref of the type.
        ref_path: String,

        /// The Rust path of the view of the type.
        view_path: String,

        /// The Rust path of the function that converts a form of the type to its view.
        view_from: String,
    },

    /// A list.
    List {
        /// The Rust type of the base element type.
        base: String,
    },

    /// An array.
    Array {
        /// The Rust type of the array.
        array: String,

        /// The Rust type of the base element type.
        base: String,

        /// The number of elements.
        len: u32,
    },

    /// A set.
    Set {
        /// The Rust type of the set.
        set: String,

        /// The Rust type of the base element type.
        base: String,
    },

    /// A map.
    Map {
        /// The Rust type of the map.
        map: String,

        /// The Rust type of a key.
        key: String,

        /// The Rust type of a value.
        value: String,
    },

    /// An optional value or a bitset, read & written through its `Element` impl.
    ///
    /// # Note
    /// - An optional field of a struct is the kind of its base type, with a presence of its own.
    /// - An `option<option<u8>>` field is an `Element`, since its base type is optional.
    Element {
        /// The Rust type of the value.
        element: String,
    },
}
