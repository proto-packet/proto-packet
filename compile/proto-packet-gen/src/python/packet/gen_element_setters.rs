use crate::FieldLayout;
use crate::python::{FieldPlan, ModuleContext, PyCode, PyType, PythonGenerator, StructPlan};
use proto_packet_tree::{
    Message, MessageField, TypeTag, WithConfig, WithDeprecated, WithFieldName, WithTypeTag,
};

/// A list, an array, a set or a map field, whose elements a form sets.
#[derive(Debug)]
pub(crate) struct ElementField<'a> {
    /// The name of the attribute.
    attr: String,

    /// The names of the element setters. (see [PythonGenerator::element_setter_names])
    names: Vec<String>,

    /// The index in the fields of the codec.
    index: usize,

    /// The type of a value.
    type_tag: &'a TypeTag,

    /// If the field is deprecated.
    is_deprecated: bool,
}

/// How the element setters of a form set an element.
#[derive(Copy, Clone, Debug)]
pub(crate) enum ElementSet {
    /// In place, in a fixed-size array of the header of a struct.
    InPlace,

    /// By writing the field again, with its other elements.
    Rewritten,

    /// Not at all, since the setters are the members of a protocol.
    Protocol,
}

/// An element setter.
#[derive(Debug)]
struct ElementSetter {
    /// The name of the method.
    name: String,

    /// The parameters after `self`, with their names.
    params: Vec<(&'static str, PyType)>,

    /// The type it returns.
    returns: PyType,

    /// The first line of its docstring.
    doc: String,

    /// The call of the method of the runtime that sets the element. (ex: `_add_element`)
    call: String,
}

impl PythonGenerator {
    //! Element Fields

    /// Gets the fields of the struct of the `plan` whose elements a form sets.
    ///
    /// # Note
    /// - With `in_header`, they are the fixed-size arrays of the header, which the `Mut` sets.
    /// - Else they are the lists, the arrays, the sets and the maps of the tail, which the `Buf`
    ///   sets.
    pub(crate) fn struct_element_fields<'a>(
        &self,
        plan: &StructPlan<'a>,
        in_header: bool,
    ) -> Vec<ElementField<'a>> {
        plan.fields
            .iter()
            .enumerate()
            .filter(|(_, field): &(usize, &FieldPlan<'a>)| match field.layout {
                FieldLayout::Bytes { .. } => in_header,
                FieldLayout::Bit { .. } => false,
                FieldLayout::Tail { .. } => !in_header,
            })
            .filter_map(|(index, field): (usize, &FieldPlan<'a>)| {
                self.element_field(field.field, field.attr.clone(), index, field.base)
            })
            .collect()
    }

    /// Gets the list, the array, the set and the map fields of the `message`.
    pub(crate) fn message_element_fields<'a>(&self, message: &'a Message) -> Vec<ElementField<'a>> {
        message
            .fields()
            .iter()
            .enumerate()
            .filter_map(|(index, field): (usize, &'a MessageField)| {
                let attr: String = self.field_attr(field, true);
                self.element_field(field, attr, index, field.type_tag())
            })
            .collect()
    }

    /// Gets the element field of the `field` with the `attr`, the `index` and the `type_tag`.
    ///
    /// # Note
    /// - A field that isn't a list, an array, a set or a map has no element setters.
    fn element_field<'a, F>(
        &self,
        field: &F,
        attr: String,
        index: usize,
        type_tag: &'a TypeTag,
    ) -> Option<ElementField<'a>>
    where
        F: WithConfig + WithFieldName + WithDeprecated,
    {
        let names: Vec<String> = self.element_setter_names(field, type_tag);
        if names.is_empty() {
            return None;
        }
        Some(ElementField {
            attr,
            names,
            index,
            type_tag,
            is_deprecated: field.is_deprecated(),
        })
    }
}

impl PythonGenerator {
    //! Element Setters

    /// Adds the element setters of the `fields` to the `code`, which set an element as `set` says.
    pub(crate) fn add_element_setters(
        &self,
        context: &ModuleContext<'_>,
        code: &mut PyCode,
        fields: &[ElementField<'_>],
        set: ElementSet,
    ) {
        for field in fields {
            for setter in self.element_setters(context, field, set) {
                code.blank();
                self.add_element_setter(code, &setter, field.is_deprecated, set);
            }
        }
    }

    /// Adds the `setter` to the `code`, of a deprecated field when `is_deprecated`.
    ///
    /// # Note
    /// - A setter of a protocol has no body and no docstring, like the getters of a `View`.
    fn add_element_setter(
        &self,
        code: &mut PyCode,
        setter: &ElementSetter,
        is_deprecated: bool,
        set: ElementSet,
    ) {
        let params: Vec<(&str, &PyType)> = setter
            .params
            .iter()
            .map(|(name, param): &(&'static str, PyType)| (*name, param))
            .collect();
        if matches!(set, ElementSet::Protocol) {
            code.method_header_params(&setter.name, &params, &setter.returns, ": ...");
            return;
        }
        code.method_header_params(&setter.name, &params, &setter.returns, ":");
        code.indent();
        self.add_made_docs(code, setter.doc.clone(), is_deprecated);
        code.line(setter.call.as_str());
        code.dedent();
    }

    /// Gets the element setters of the `field`, which set an element as `set` says.
    ///
    /// # Note
    /// - A setter takes an element and a value of a map as their `View`, and a key as its native
    ///   value.
    /// - The elements of a set are native values too, since they are sorted.
    fn element_setters(
        &self,
        context: &ModuleContext<'_>,
        field: &ElementField<'_>,
        set: ElementSet,
    ) -> Vec<ElementSetter> {
        match field.type_tag {
            TypeTag::List { base } | TypeTag::Array { base, .. } => {
                vec![self.list_element_setter(context, field, base, set)]
            }
            TypeTag::Set { base } => self.set_element_setters(context, field, base),
            TypeTag::Map { key, value } => self.map_element_setters(context, field, key, value),
            _ => Vec::default(),
        }
    }

    /// Gets the element setter of the list or the array `field` with the `base` type.
    ///
    /// # Note
    /// - The setter of a `Mut` sets the element in place, as `set` says.
    fn list_element_setter(
        &self,
        context: &ModuleContext<'_>,
        field: &ElementField<'_>,
        base: &TypeTag,
        set: ElementSet,
    ) -> ElementSetter {
        let (attr, index): (&str, usize) = (field.attr.as_str(), field.index);
        let (doc, function): (String, &str) = match set {
            ElementSet::InPlace => (
                format!("Sets the element at the `index` of the `{attr}` field, in place."),
                "_set_array_element",
            ),
            ElementSet::Rewritten | ElementSet::Protocol => (
                format!("Sets the element at the `index` of the `{attr}` field."),
                "_set_element",
            ),
        };
        ElementSetter {
            name: field.names[0].clone(),
            params: vec![
                ("index", PyType::name("int")),
                ("value", self.view_type(context, base)),
            ],
            returns: PyType::name("None"),
            doc,
            call: format!("self.{function}({index}, index, value)"),
        }
    }

    /// Gets the element setters of the set `field` with the `base` type.
    fn set_element_setters(
        &self,
        context: &ModuleContext<'_>,
        field: &ElementField<'_>,
        base: &TypeTag,
    ) -> Vec<ElementSetter> {
        let (attr, index): (&str, usize) = (field.attr.as_str(), field.index);
        let element: PyType = self.native_type(context, base);
        vec![
            ElementSetter {
                name: field.names[0].clone(),
                params: vec![("value", element.clone())],
                returns: PyType::name("bool"),
                doc: format!(
                    "Adds the `value` to the `{attr}` field. Returns if it wasn't in the set."
                ),
                call: format!("return self._add_element({index}, value)"),
            },
            ElementSetter {
                name: field.names[1].clone(),
                params: vec![("value", element)],
                returns: PyType::name("bool"),
                doc: format!(
                    "Removes the `value` from the `{attr}` field. Returns if it was in the set."
                ),
                call: format!("return self._remove_element({index}, value)"),
            },
        ]
    }

    /// Gets the element setters of the map `field` with the `key` and the `value` types.
    fn map_element_setters(
        &self,
        context: &ModuleContext<'_>,
        field: &ElementField<'_>,
        key: &TypeTag,
        value: &TypeTag,
    ) -> Vec<ElementSetter> {
        let (attr, index): (&str, usize) = (field.attr.as_str(), field.index);
        let key: PyType = self.native_type(context, key);
        vec![
            ElementSetter {
                name: field.names[0].clone(),
                params: vec![
                    ("key", key.clone()),
                    ("value", self.view_type(context, value)),
                ],
                returns: PyType::name("None"),
                doc: format!("Sets the value of the `key` of the `{attr}` field."),
                call: format!("self._set_entry({index}, key, value)"),
            },
            ElementSetter {
                name: field.names[1].clone(),
                params: vec![("key", key)],
                returns: PyType::name("bool"),
                doc: format!(
                    "Removes the `key` from the `{attr}` field. Returns if it was in the map."
                ),
                call: format!("return self._remove_entry({index}, key)"),
            },
        ]
    }
}
