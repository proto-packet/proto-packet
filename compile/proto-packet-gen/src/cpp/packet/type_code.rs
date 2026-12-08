use crate::cpp::Specialization;
use code_gen::Block;

/// The code of a struct, a message or a variant, for its two headers.
///
/// # Note
/// - The declaration header has the type, & the declarations of its operators & its codec.
/// - The public header has the definitions of its operators & of the functions of its codec.
#[must_use]
pub(crate) struct TypeCode {
    /// The type & the declarations of its operators, in its namespace.
    pub(crate) native: Block,

    /// The declaration of the codec, in the namespace of the codecs.
    pub(crate) codec: Specialization,

    /// The definitions of the operators, in the namespace of the type.
    pub(crate) operators: Block,

    /// The definitions of the functions of the codec, in the namespace of the codecs.
    pub(crate) functions: Block,
}
