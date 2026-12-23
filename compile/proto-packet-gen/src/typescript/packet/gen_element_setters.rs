use crate::is_byte;
use crate::typescript::packet::gen_forms::FormMethod;
use crate::typescript::{FileContext, ScriptExpr};
use proto_packet_tree::TypeTag;

/// A field of a struct or a message whose elements a form sets.
pub(super) struct ElementField<'a> {
    /// The name in the code.
    pub(super) name: &'a str,

    /// The type, without the `option` of an optional struct field.
    pub(super) type_tag: &'a TypeTag,

    /// Whether the field can be absent.
    pub(super) is_optional: bool,

    /// Whether the field is deprecated.
    pub(super) is_deprecated: bool,
}

impl FileContext<'_> {
    //! Element Setters

    /// Gets the setter of an element of the fixed-size array `field` at the `offset` of a struct, in place.
    ///
    /// # Note
    /// - An optional array has its `presence`, which is the offset of its presence bit and the bit.
    /// - A field that isn't an array, or is an array of `u8`, has none.
    pub(super) fn array_element_setter(
        &mut self,
        field: &ElementField,
        offset: usize,
        presence: Option<(usize, u8)>,
    ) -> Option<FormMethod> {
        let TypeTag::Array { base, .. } = field.type_tag else {
            return None;
        };
        if is_byte(base) {
            return None;
        }
        let mut args: Vec<String> = vec![
            offset.to_string(),
            self.codec(field.type_tag),
            "index".to_string(),
            "value".to_string(),
        ];
        if let Some((presence, bit)) = presence {
            args.extend([presence.to_string(), bit.to_string()]);
        }
        let doc: String = format!(
            "Sets the element at the `index` of the `{}` field, in place.",
            field.name
        );
        Some(FormMethod {
            doc: Self::element_doc(field, doc, Self::index_notes(field)),
            name: self.element_setter_names(field).remove(0),
            params: vec![
                ("index", "number".to_string()),
                ("value", self.build_type(base)),
            ],
            result: "void",
            call: ScriptExpr::Call(
                "this.$setElement".to_string(),
                args.into_iter().map(ScriptExpr::Text).collect(),
            ),
        })
    }

    /// Gets the element setters of the list, array, set or map `field`, which write the field anew.
    ///
    /// # Note
    /// - The `apply` fn gets the call that changes the field with an edit of the runtime.
    /// - A field of another type, or a list or an array of `u8`, has none.
    pub(super) fn edited_element_setters<F>(
        &mut self,
        field: &ElementField,
        apply: F,
    ) -> Vec<FormMethod>
    where
        F: Fn(ScriptExpr) -> ScriptExpr,
    {
        let names: Vec<String> = self.element_setter_names(field);
        if names.is_empty() {
            return Vec::default();
        }
        let codec: String = self.codec(field.type_tag);
        let edit = |callee: &str, args: &[&str]| -> ScriptExpr {
            let args: Vec<&str> = std::iter::once(codec.as_str())
                .chain(args.iter().copied())
                .collect();
            apply(ScriptExpr::call(callee, args.as_slice()))
        };
        let name: &str = field.name;
        match field.type_tag {
            TypeTag::List { base } | TypeTag::Array { base, .. } => {
                let doc: String = format!("Sets the element at the `index` of the `{name}` field.");
                vec![FormMethod {
                    doc: Self::element_doc(field, doc, Self::index_notes(field)),
                    name: names[0].clone(),
                    params: vec![
                        ("index", "number".to_string()),
                        ("value", self.build_type(base)),
                    ],
                    result: "void",
                    call: edit("pp.listWithElement", &["index", "value"]),
                }]
            }
            TypeTag::Set { base } => {
                let native: String = self.native_type(base);
                let absent: Vec<&str> =
                    Self::absent_notes(field, "An absent field gets its first element.");
                vec![
                    FormMethod {
                        doc: Self::element_doc(
                            field,
                            format!(
                                "Adds the `value` to the `{name}` field, and gets if it wasn't in the set."
                            ),
                            absent,
                        ),
                        name: names[0].clone(),
                        params: vec![("value", native.clone())],
                        result: "boolean",
                        call: edit("pp.setWithElement", &["value"]),
                    },
                    FormMethod {
                        doc: Self::element_doc(
                            field,
                            format!(
                                "Removes the `value` from the `{name}` field, and gets if it was in the set."
                            ),
                            Vec::default(),
                        ),
                        name: names[1].clone(),
                        params: vec![("value", native)],
                        result: "boolean",
                        call: edit("pp.setWithoutElement", &["value"]),
                    },
                ]
            }
            TypeTag::Map { key, value } => {
                let key: String = self.native_type(key);
                let absent: Vec<&str> =
                    Self::absent_notes(field, "An absent field gets its first entry.");
                vec![
                    FormMethod {
                        doc: Self::element_doc(
                            field,
                            format!("Sets the value of the `key` of the `{name}` field."),
                            absent,
                        ),
                        name: names[0].clone(),
                        params: vec![("key", key.clone()), ("value", self.build_type(value))],
                        result: "void",
                        call: edit("pp.mapWithEntry", &["key", "value"]),
                    },
                    FormMethod {
                        doc: Self::element_doc(
                            field,
                            format!(
                                "Removes the entry of the `key` from the `{name}` field, and gets if it was in the map."
                            ),
                            Vec::default(),
                        ),
                        name: names[1].clone(),
                        params: vec![("key", key)],
                        result: "boolean",
                        call: edit("pp.mapWithoutEntry", &["key"]),
                    },
                ]
            }
            _ => Vec::default(),
        }
    }

    /// Gets the names of the element setters of the `field`.
    fn element_setter_names(&self, field: &ElementField) -> Vec<String> {
        self.generator()
            .element_setter_names(field.name, field.type_tag)
    }

    /// Gets the notes of the doc of the setter of an element of the list or the array `field`.
    fn index_notes(field: &ElementField) -> Vec<&'static str> {
        let mut notes: Vec<&str> =
            vec!["An `index` past the last element throws an `IndexOutOfRange` error."];
        if field.is_optional {
            notes.push("An absent field has no elements.");
        }
        notes
    }

    /// Gets the notes of the doc of the adder of an element of the set or the map `field`.
    ///
    /// # Note
    /// - The `note` is how an absent field gets its first element, which only an optional field has.
    fn absent_notes(field: &ElementField, note: &'static str) -> Vec<&'static str> {
        if field.is_optional {
            vec![note]
        } else {
            Vec::default()
        }
    }

    /// Gets the lines of the doc of an element setter of the `field`, from its `summary` and its
    /// `notes`.
    ///
    /// # Note
    /// - A setter of a deprecated field is deprecated too.
    fn element_doc(field: &ElementField, summary: String, notes: Vec<&str>) -> Vec<String> {
        let mut lines: Vec<String> = vec![summary];
        if !notes.is_empty() {
            lines.push(String::default());
            lines.extend(notes.iter().map(|note: &&str| format!("- {note}")));
        }
        if field.is_deprecated {
            lines.push(String::default());
            lines.push("@deprecated".to_string());
        }
        lines
    }
}
