use crate::TypeLevels;
use crate::python::{ModuleContext, PyExpr, PythonGenerator};
use proto_packet_tree::TypeTag;

impl PythonGenerator {
    //! Levels
    //!
    //! # Note
    //! - Only a type that can run out of levels counts them. (see [TypeLevels::is_counted])
    //! - Any other type passes on the levels it is given, since its values always fit in them.
    //! - Where a type that counts holds one that doesn't, the most levels of it are checked.

    /// Checks if a value of the `type_tag` is a level below a type with the `levels`.
    ///
    /// # Note
    /// - Only a type that counts its levels has values a level below it.
    /// - A value that can't hold a struct, a message or a variant doesn't need levels.
    pub(crate) fn is_nested(
        &self,
        context: &ModuleContext<'_>,
        levels: TypeLevels,
        type_tag: &TypeTag,
    ) -> bool {
        levels.is_counted() && context.type_levels(type_tag).is_nesting()
    }

    /// Gets the code of the levels given to a value. (see [Self::is_nested])
    pub(crate) fn levels_arg(&self, is_nested: bool) -> PyExpr {
        PyExpr::atom(if is_nested { "levels - 1" } else { "levels" })
    }

    /// Gets the `levels` and `counted` arguments of the codec of a type with the `levels`.
    pub(crate) fn codec_level_args(&self, levels: TypeLevels) -> Vec<PyExpr> {
        let mut args: Vec<PyExpr> = Vec::default();
        if let Some(most) = levels.most() {
            args.push(PyExpr::atom(format!("levels={most}")));
        }
        if levels.is_counted() {
            args.push(PyExpr::atom("counted=True"));
        }
        args
    }
}
