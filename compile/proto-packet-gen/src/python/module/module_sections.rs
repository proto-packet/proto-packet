use crate::python::{PyCode, PyExpr};

/// The sections of the code of a module, which each type adds to.
///
/// # Note
/// - The classes of the types come first, then the classes of their forms and of their codecs.
/// - Then the codecs are created, with what they use, and then their members are defined.
/// - So a codec is created before a codec of a collection holds it, even in a cycle of types.
#[derive(Debug, Default)]
pub(crate) struct ModuleSections {
    /// The class of each type, and of each case of a variant.
    pub(crate) classes: Vec<PyCode>,

    /// The classes of the forms of each struct, message and variant. (ex: `PointRef`)
    pub(crate) forms: Vec<PyCode>,

    /// The class of the codec of each struct and message.
    pub(crate) codec_classes: Vec<PyCode>,

    /// The codec of each type. (ex: `_Point = _Point__Codec(Point, 8)`)
    pub(crate) codecs: Vec<(String, PyExpr)>,

    /// The constants the codecs use, after the codecs of the types of other modules.
    pub(crate) constants: Vec<(String, PyExpr)>,

    /// The statements that define the members of the codecs.
    pub(crate) defines: Vec<PyExpr>,
}
