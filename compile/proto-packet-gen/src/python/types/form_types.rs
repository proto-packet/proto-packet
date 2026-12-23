use crate::is_byte;
use crate::python::{ModuleContext, PyType, PythonGenerator};
use proto_packet_tree::{GeneralType, TypeTag};

impl PythonGenerator {
    //! Ref Types

    /// Gets the Python type of a value of the `type_tag` that a `Ref` reads.
    ///
    /// # Note
    /// - A struct, a message and a variant is its `Ref`, and bytes are a `memoryview`.
    /// - A list, an array, a set and a map is a view of its encoded bytes. (ex: `pp.ListRef[int]`)
    /// - The elements of a set and the keys of a map are decoded, so they are native types.
    pub(crate) fn ref_type(&self, context: &ModuleContext<'_>, type_tag: &TypeTag) -> PyType {
        match type_tag {
            TypeTag::General(GeneralType::Bitset) => PyType::name("pp.BitsRef"),
            TypeTag::Named(name) if !context.is_enum(type_tag) => {
                PyType::name(format!("{}Ref", context.class_ref(name)))
            }
            TypeTag::List { base } | TypeTag::Array { base, .. } => {
                if is_byte(base) {
                    PyType::name("memoryview")
                } else if matches!(**base, TypeTag::General(GeneralType::Boolean)) {
                    PyType::name("pp.BitsRef")
                } else {
                    PyType::subscript("pp.ListRef", vec![self.ref_type(context, base)])
                }
            }
            TypeTag::Set { base } => {
                PyType::subscript("pp.SetRef", vec![self.native_type(context, base)])
            }
            TypeTag::Map { key, value } => PyType::subscript(
                "pp.MapRef",
                vec![
                    self.native_type(context, key),
                    self.ref_type(context, value),
                ],
            ),
            TypeTag::Option { base } => self.optional_ref_type(context, base),
            _ => self.native_type(context, type_tag),
        }
    }

    /// Gets the Python type of an optional value of the `base` type that a `Ref` reads.
    pub(crate) fn optional_ref_type(&self, context: &ModuleContext<'_>, base: &TypeTag) -> PyType {
        let base_type: PyType = self.ref_type(context, base);
        if matches!(base, TypeTag::Option { .. }) {
            PyType::subscript("pp.Some", vec![base_type]).optional()
        } else {
            base_type.optional()
        }
    }
}

impl PythonGenerator {
    //! View Types

    /// Gets the Python type of a value of the `type_tag` that a `View` has.
    ///
    /// # Note
    /// - It is a type that the native type and the type of a `Ref` both are.
    /// - A struct, a message and a variant is its `View`, and bytes are `bytes` or a `memoryview`.
    /// - A list, an array, a set and a map is any one. (ex: `pp.ListView[int]`)
    pub(crate) fn view_type(&self, context: &ModuleContext<'_>, type_tag: &TypeTag) -> PyType {
        match type_tag {
            TypeTag::General(GeneralType::Bitset) => {
                PyType::subscript("pp.ListView", vec![PyType::name("bool")])
            }
            TypeTag::Named(name) if !context.is_enum(type_tag) => {
                PyType::name(format!("{}View", context.class_ref(name)))
            }
            TypeTag::List { base } | TypeTag::Array { base, .. } => {
                if is_byte(base) {
                    PyType::name("bytes").or(PyType::name("memoryview"))
                } else {
                    PyType::subscript("pp.ListView", vec![self.view_type(context, base)])
                }
            }
            TypeTag::Set { base } => {
                PyType::subscript("pp.SetView", vec![self.native_type(context, base)])
            }
            TypeTag::Map { key, value } => PyType::subscript(
                "pp.MapView",
                vec![
                    self.native_type(context, key),
                    self.view_type(context, value),
                ],
            ),
            TypeTag::Option { base } => self.optional_view_type(context, base),
            _ => self.native_type(context, type_tag),
        }
    }

    /// Gets the Python type of an optional value of the `base` type that a `View` has.
    pub(crate) fn optional_view_type(&self, context: &ModuleContext<'_>, base: &TypeTag) -> PyType {
        let base_type: PyType = self.view_type(context, base);
        if matches!(base, TypeTag::Option { .. }) {
            PyType::subscript("pp.Some", vec![base_type]).optional()
        } else {
            base_type.optional()
        }
    }
}
