use proto_packet_tree::{FixedType, QualifiedName, TypeTag};
use std::num::NonZeroU32;

/// The C type of a value, with the boxes of the member that holds it.
#[must_use]
#[derive(Clone, Eq, PartialEq, Hash, Debug)]
pub(crate) enum CType {
    /// A scalar of the runtime, with its type tag. (ex: `u32` or `string`)
    Scalar(TypeTag),

    /// A fixed-point decimal, a scalar of the runtime whose `pp_type` the generated code has.
    Fixed(FixedType),

    /// An enum, a struct, a message or a variant.
    Named(QualifiedName),

    /// A list of the element type.
    List(Box<CType>),

    /// A set of the element type.
    Set(Box<CType>),

    /// A map of the key type and the value type.
    Map(Box<CType>, Box<CType>),

    /// A C array of the length and the element type.
    Array(NonZeroU32, Box<CType>),

    /// An optional value, stored next to its presence.
    Option(Box<CType>),

    /// An optional value in a box, which is a pointer that is `NULL` when the value is absent.
    OptionBox(Box<CType>),

    /// A value in a box, which is a pointer that is never `NULL`.
    Boxed(Box<CType>),
}

impl CType {
    //! Construction

    /// Creates the C type of the `type_tag`.
    pub(crate) fn new(type_tag: &TypeTag) -> Self {
        match type_tag {
            TypeTag::Named(name) => Self::Named(name.clone()),
            TypeTag::List { base } => Self::List(Self::boxed(base)),
            TypeTag::Set { base } => Self::Set(Self::boxed(base)),
            TypeTag::Map { key, value } => Self::Map(Self::boxed(key), Self::boxed(value)),
            TypeTag::Array { len, base } => Self::Array(*len, Self::boxed(base)),
            TypeTag::Option { base } => Self::Option(Self::boxed(base)),
            TypeTag::General(_)
            | TypeTag::Integer(_)
            | TypeTag::Float(_)
            | TypeTag::Probability(_)
            | TypeTag::Time(_) => Self::Scalar(type_tag.clone()),
            TypeTag::Fixed(fixed) => Self::Fixed(*fixed),
        }
    }

    /// Creates the boxed C type of the `type_tag`.
    fn boxed(type_tag: &TypeTag) -> Box<Self> {
        Box::new(Self::new(type_tag))
    }

    /// Creates the C type of a struct field or a variant case of the `type_tag`.
    ///
    /// # Note
    /// - A member `is_held_boxed` is a pointer, which is `NULL` when an optional value is absent.
    pub(crate) fn member(type_tag: &TypeTag, is_held_boxed: bool) -> Self {
        match (is_held_boxed, type_tag) {
            (false, _) => Self::new(type_tag),
            (true, TypeTag::Option { base }) => Self::OptionBox(Self::boxed(base)),
            (true, _) => Self::Boxed(Self::boxed(type_tag)),
        }
    }

    /// Creates the C type of a message field of the `type_tag`, which is an option of its member
    /// type.
    ///
    /// # Note
    /// - A boxed field is a pointer that is `NULL` when the field is absent.
    pub(crate) fn message_field(type_tag: &TypeTag, is_held_boxed: bool) -> Self {
        match Self::member(type_tag, is_held_boxed) {
            Self::Boxed(base) => Self::OptionBox(base),
            member => Self::Option(Box::new(member)),
        }
    }
}

impl CType {
    //! Properties

    /// Gets the type tag of the encoded values.
    ///
    /// # Note
    /// - A box is encoded as the value in it.
    pub(crate) fn type_tag(&self) -> TypeTag {
        match self {
            Self::Scalar(type_tag) => type_tag.clone(),
            Self::Fixed(fixed) => TypeTag::Fixed(*fixed),
            Self::Named(name) => TypeTag::Named(name.clone()),
            Self::List(base) => base.type_tag().to_list(),
            Self::Set(base) => base.type_tag().to_set(),
            Self::Map(key, value) => TypeTag::map(key.type_tag(), value.type_tag()),
            Self::Array(len, base) => base.type_tag().to_array(*len),
            Self::Option(base) | Self::OptionBox(base) => base.type_tag().to_option(),
            Self::Boxed(base) => base.type_tag(),
        }
    }

    /// Gets the C types this one holds.
    pub(crate) fn children(&self) -> Vec<&CType> {
        match self {
            Self::Scalar(_) | Self::Fixed(_) | Self::Named(_) => Vec::default(),
            Self::Map(key, value) => vec![key, value],
            Self::List(base)
            | Self::Set(base)
            | Self::Array(_, base)
            | Self::Option(base)
            | Self::OptionBox(base)
            | Self::Boxed(base) => vec![base],
        }
    }

    /// Checks if the C type is a struct the generated code declares. (ex: a list)
    pub(crate) fn is_shape_struct(&self) -> bool {
        matches!(
            self,
            Self::List(_) | Self::Set(_) | Self::Map(_, _) | Self::Option(_)
        )
    }
}
