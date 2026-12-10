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

    /// Gets the `counted` argument of the codec of a type with the `levels`, if it counts them.
    pub(crate) fn counted_arg(&self, levels: TypeLevels) -> Option<PyExpr> {
        levels.is_counted().then(|| PyExpr::atom("counted=True"))
    }
}
