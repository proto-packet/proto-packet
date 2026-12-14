use crate::csharp::CSharpContext;
use crate::is_byte;
use proto_packet_tree::{GeneralType, TypeTag};

/// A form whose values are seen through views.
#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub(crate) enum ViewSource {
    /// The native values.
    Native,

    /// The refs.
    Ref,
}

/// How a value of a form is converted to its view.
#[derive(Copy, Clone, Eq, PartialEq, Debug)]
enum ViewConversion {
    /// The value is its view.
    Same,

    /// The value is a reference to its view, so a collection of them is a collection of views.
    Reference,

    /// The value is boxed, or converted, to its view.
    Implicit,

    /// The value is mapped to its view.
    Mapped,
}

impl CSharpContext {
    //! View Conversions

    /// Gets the C# view of the C# `value` of the `type_tag` from the `source`.
    ///
    /// # Note
    /// - The `depth` is the number of lambdas around the value, so their parameters differ.
    pub(crate) fn view_of(
        &self,
        source: ViewSource,
        type_tag: &TypeTag,
        value: &str,
        depth: usize,
    ) -> String {
        if self.view_conversion(source, type_tag) != ViewConversion::Mapped {
            return value.to_string();
        }
        let local: String = format!("e{depth}");
        match type_tag {
            TypeTag::List { base } | TypeTag::Array { base, .. } => format!(
                "new global::ProtoPacket.ViewList<{}, {}>({value}, static {local} => {})",
                self.source_type_of(source, base),
                self.view_type_of(base),
                self.view_of(source, base, local.as_str(), depth + 1)
            ),
            TypeTag::Set { base } => format!(
                "new global::ProtoPacket.ViewCollection<{}, {}>({value}, static {local} => {})",
                self.source_key_type_of(source, base),
                self.view_key_type_of(base),
                self.key_view_of(source, base, local.as_str(), depth + 1)
            ),
            TypeTag::Map { key, value: item } => {
                let key_native: String = self.key_type_of(key);
                let key_view: String = self.view_key_type_of(key);
                let item_view: String = self.view_type_of(item);
                let key_var: String = format!("k{depth}");
                let val_var: String = format!("v{depth}");
                if source == ViewSource::Native {
                    let is_same: bool = self.key_conversion(source, key) == ViewConversion::Same
                        && self.view_conversion(source, item) == ViewConversion::Same;
                    if is_same {
                        format!(
                            "new global::ProtoPacket.DictionaryViewMap<{key_native}, {item_view}>({value})"
                        )
                    } else {
                        format!(
                            "new global::ProtoPacket.DictionaryViewMap<{key_native}, {}, {key_view}, {item_view}>({value}, static {key_var} => {}, static {val_var} => {})",
                            self.type_of(item),
                            self.key_view_of(source, key, key_var.as_str(), depth + 1),
                            self.view_of(source, item, val_var.as_str(), depth + 1)
                        )
                    }
                } else {
                    format!(
                        "new global::ProtoPacket.ViewMap<{key_native}, {}, {}, {key_view}, {item_view}>({value}, static {key_var} => {}, static {val_var} => {})",
                        self.ref_key_type_of(key),
                        self.ref_type_of(item),
                        self.key_view_of(source, key, key_var.as_str(), depth + 1),
                        self.view_of(source, item, val_var.as_str(), depth + 1)
                    )
                }
            }
            TypeTag::Option { base } => self.option_view_of(source, base, value, depth),
            _ => value.to_string(),
        }
    }

    /// Gets the C# view of the C# `value` of a key of the `type_tag` from the `source`.
    fn key_view_of(
        &self,
        source: ViewSource,
        type_tag: &TypeTag,
        value: &str,
        depth: usize,
    ) -> String {
        match type_tag {
            TypeTag::Option { base }
                if self.key_conversion(source, type_tag) == ViewConversion::Mapped =>
            {
                self.present_view_of(source, base, value, depth)
            }
            _ => self.view_of(source, type_tag, value, depth),
        }
    }

    /// Gets the C# view of the C# `value` of an option of the `base` type from the `source`.
    fn option_view_of(
        &self,
        source: ViewSource,
        base: &TypeTag,
        value: &str,
        depth: usize,
    ) -> String {
        if matches!(base, TypeTag::Option { .. }) {
            return self.present_view_of(source, base, value, depth);
        }
        let local: String = format!("v{depth}");
        let view_type: String = self.view_type_of(base);
        let view: String = self.view_of(source, base, local.as_str(), depth + 1);
        if view_type == Self::MEMORY {
            let condition: String = format!("{value} is {{ }} {local}");
            return Self::present_or_null(view_type.as_str(), condition.as_str(), view.as_str());
        }
        format!("{value} is {{ }} {local} ? ({view_type}){view} : null")
    }

    /// Gets the C# view of the C# `value` of an `Option` of the `base` type from the `source`.
    fn present_view_of(
        &self,
        source: ViewSource,
        base: &TypeTag,
        value: &str,
        depth: usize,
    ) -> String {
        let local: String = format!("v{depth}");
        format!(
            "{value}.TryGetValue(out {} {local}) ? new global::ProtoPacket.Option<{}>({}) : default",
            self.source_type_of(source, base),
            self.view_type_of(base),
            self.view_of(source, base, local.as_str(), depth + 1)
        )
    }

    /// Gets how a value of the `type_tag` from the `source` is converted to its view.
    fn view_conversion(&self, source: ViewSource, type_tag: &TypeTag) -> ViewConversion {
        let is_native: bool = source == ViewSource::Native;
        let collection = |is_same: bool, is_reference: bool| match (is_same, is_native) {
            (true, false) => ViewConversion::Implicit,
            (_, true) if is_same || is_reference => ViewConversion::Reference,
            _ => ViewConversion::Mapped,
        };
        if self.is_decoded(type_tag) || matches!(type_tag, TypeTag::General(GeneralType::String)) {
            return ViewConversion::Same;
        }
        match type_tag {
            TypeTag::List { base } | TypeTag::Array { base, .. } if is_byte(base) => {
                if is_native {
                    ViewConversion::Implicit
                } else {
                    ViewConversion::Same
                }
            }
            TypeTag::Named(_) => {
                if is_native {
                    ViewConversion::Reference
                } else {
                    ViewConversion::Implicit
                }
            }
            TypeTag::List { base } | TypeTag::Array { base, .. } => {
                let element: ViewConversion = self.view_conversion(source, base);
                collection(
                    element == ViewConversion::Same,
                    element == ViewConversion::Reference,
                )
            }
            TypeTag::Set { base } => {
                let element: ViewConversion = self.key_conversion(source, base);
                collection(
                    element == ViewConversion::Same,
                    element == ViewConversion::Reference,
                )
            }
            TypeTag::Map { key, value } => {
                let is_same: bool = self.key_conversion(source, key) == ViewConversion::Same
                    && self.view_conversion(source, value) == ViewConversion::Same;
                if is_native {
                    ViewConversion::Mapped
                } else if is_same {
                    ViewConversion::Implicit
                } else {
                    ViewConversion::Mapped
                }
            }
            TypeTag::Option { base } if matches!(**base, TypeTag::Option { .. }) => {
                match self.view_conversion(source, base) {
                    ViewConversion::Same => ViewConversion::Same,
                    _ => ViewConversion::Mapped,
                }
            }
            TypeTag::Option { base } => match self.view_conversion(source, base) {
                ViewConversion::Implicit if is_native => ViewConversion::Mapped,
                conversion => conversion,
            },
            _ => ViewConversion::Same,
        }
    }

    /// Gets how a key of the `type_tag` from the `source` is converted to its view.
    ///
    /// # Note
    /// - An optional key is an `Option` in each form.
    fn key_conversion(&self, source: ViewSource, type_tag: &TypeTag) -> ViewConversion {
        match type_tag {
            TypeTag::Option { base } if !self.is_decoded(type_tag) => {
                match self.view_conversion(source, base) {
                    ViewConversion::Same => ViewConversion::Same,
                    _ => ViewConversion::Mapped,
                }
            }
            _ => self.view_conversion(source, type_tag),
        }
    }

    /// Gets the C# type of the values of the `type_tag` in the `source`.
    fn source_type_of(&self, source: ViewSource, type_tag: &TypeTag) -> String {
        match source {
            ViewSource::Native => self.type_of(type_tag),
            ViewSource::Ref => self.ref_type_of(type_tag),
        }
    }

    /// Gets the C# type of the keys of the `type_tag` in the `source`.
    fn source_key_type_of(&self, source: ViewSource, type_tag: &TypeTag) -> String {
        match source {
            ViewSource::Native => self.key_type_of(type_tag),
            ViewSource::Ref => self.ref_key_type_of(type_tag),
        }
    }
}
