use crate::is_byte;
use crate::typescript::FileContext;
use proto_packet_tree::{GeneralType, TypeDec, TypeTag};

/// A form of the values of a type in the code, other than its native value.
#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub(crate) enum Form {
    /// The read-only interface of any form. (ex: `PointView`)
    View,

    /// The ref of encoded bytes. (ex: `PointRef`)
    Ref,
}

impl Form {
    //! Properties

    /// Gets the suffix of the name of a type of the form.
    pub(crate) const fn suffix(self) -> &'static str {
        match self {
            Self::View => "View",
            Self::Ref => "Ref",
        }
    }
}

impl FileContext<'_> {
    //! Form Types

    /// Gets the type of a value of the `type_tag` in the `form`.
    ///
    /// # Note
    /// - A struct, a message or a variant is its form, and an enum or a scalar its native value.
    /// - A list or an array is a `pp.ListView`, a set a `pp.SetView` and a map a `pp.MapView`.
    /// - A set or a map is searched by native values, and has the forms of its elements.
    /// - The bytes of a list or an array of `u8` are a `Uint8Array`.
    pub(crate) fn form_type(&mut self, type_tag: &TypeTag, form: Form) -> String {
        match type_tag {
            TypeTag::General(GeneralType::Bitset) => "pp.ListView<boolean>".to_string(),
            TypeTag::Named(name) => {
                let has_forms: bool = matches!(
                    self.project.type_dec_with_name(name.to_ref()),
                    Some(TypeDec::Struct(_) | TypeDec::Message(_) | TypeDec::Variant(_))
                );
                if has_forms {
                    self.named_form(name.to_ref(), form.suffix())
                } else {
                    self.native_type(type_tag)
                }
            }
            TypeTag::List { base } | TypeTag::Array { base, .. } => {
                if is_byte(base) {
                    "Uint8Array".to_string()
                } else {
                    format!("pp.ListView<{}>", self.form_type(base, form))
                }
            }
            TypeTag::Set { base } => {
                let native: String = self.native_type(base);
                let element: String = self.form_type(base, form);
                if native == element {
                    format!("pp.SetView<{native}>")
                } else {
                    format!("pp.SetView<{native}, {element}>")
                }
            }
            TypeTag::Map { key, value } => {
                let native: String = self.native_type(key);
                let element: String = self.form_type(key, form);
                let value: String = self.form_type(value, form);
                if native == element {
                    format!("pp.MapView<{native}, {value}>")
                } else {
                    format!("pp.MapView<{native}, {value}, {element}>")
                }
            }
            TypeTag::Option { base } if matches!(**base, TypeTag::Option { .. }) => {
                format!("[{}] | null", self.form_type(base, form))
            }
            TypeTag::Option { base } => format!("{} | null", self.form_type(base, form)),
            _ => self.native_type(type_tag),
        }
    }

    /// Gets the type of a value of the `type_tag` that a setter takes, which is a native value or a
    /// builder.
    ///
    /// # Note
    /// - A value that holds a list, a set, a map or a struct, a message or a variant is a builder.
    pub(crate) fn build_type(&mut self, type_tag: &TypeTag) -> String {
        let native: String = self.native_type(type_tag);
        if self.is_built(type_tag) {
            format!("pp.Build<{native}>")
        } else {
            native
        }
    }

    /// Checks if a value of the `type_tag` can be a builder, other than its native value.
    fn is_built(&self, type_tag: &TypeTag) -> bool {
        match type_tag {
            TypeTag::General(general) => matches!(general, GeneralType::Bitset),
            TypeTag::Integer(_)
            | TypeTag::Float(_)
            | TypeTag::Fixed(_)
            | TypeTag::Probability(_)
            | TypeTag::Time(_) => false,
            TypeTag::Named(name) => !matches!(
                self.project.type_dec_with_name(name.to_ref()),
                Some(TypeDec::Enum(_)) | None
            ),
            TypeTag::List { base } | TypeTag::Array { base, .. } => !is_byte(base),
            TypeTag::Set { .. } | TypeTag::Map { .. } => true,
            TypeTag::Option { base } => self.is_built(base),
        }
    }
}
