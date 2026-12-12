use crate::csharp::CSharpContext;
use crate::is_byte;
use proto_packet_tree::{GeneralType, QualifiedNameRef, TypeTag};

impl CSharpContext {
    //! Constants

    /// The C# type of the bytes of a ref.
    pub(crate) const MEMORY: &str = "global::System.ReadOnlyMemory<byte>";

    /// Gets the C# value that is the `present` C# value of the `value_type` when the `condition`
    /// holds, or else `null`.
    ///
    /// # Note
    /// - Memory is cast to its nullable type, since `null` converts to empty memory.
    pub(crate) fn present_or_null(value_type: &str, condition: &str, present: &str) -> String {
        if value_type == Self::MEMORY {
            format!("{condition} ? ({}?){present} : null", Self::MEMORY)
        } else {
            format!("{condition} ? {present} : null")
        }
    }
}

impl CSharpContext {
    //! Form Paths

    /// Gets the C# path of the ref of the type with the linked `name`.
    pub(crate) fn ref_path(&self, name: QualifiedNameRef<'_>) -> String {
        format!("{}Ref", self.type_path(name))
    }

    /// Gets the C# path of the builder of the type with the linked `name`.
    pub(crate) fn builder_path(&self, name: QualifiedNameRef<'_>) -> String {
        format!("{}Builder", self.type_path(name))
    }
}

impl CSharpContext {
    //! Refs

    /// Checks if the values of the `type_tag` are decoded when they are read, so they are their own
    /// refs.
    ///
    /// # Note
    /// - A string is decoded too, but it is read with the codec of strings.
    pub(crate) fn is_decoded(&self, type_tag: &TypeTag) -> bool {
        match type_tag {
            TypeTag::General(general) => !matches!(general, GeneralType::String),
            TypeTag::Integer(_)
            | TypeTag::Float(_)
            | TypeTag::Fixed(_)
            | TypeTag::Probability(_)
            | TypeTag::Time(_) => true,
            TypeTag::Named(_) => self.layout().is_enum(type_tag),
            TypeTag::List { .. } | TypeTag::Array { .. } => false,
            TypeTag::Set { .. } | TypeTag::Map { .. } => false,
            TypeTag::Option { base } => self.is_decoded(base),
        }
    }

    /// Gets the C# type of the refs of the `type_tag`.
    ///
    /// # Note
    /// - A list or an array of `u8` is the memory of its bytes.
    pub(crate) fn ref_type_of(&self, type_tag: &TypeTag) -> String {
        if self.is_decoded(type_tag) {
            return self.type_of(type_tag);
        }
        match type_tag {
            TypeTag::Named(name) => self.ref_path(name.to_ref()),
            TypeTag::List { base } | TypeTag::Array { base, .. } if is_byte(base) => {
                Self::MEMORY.to_string()
            }
            TypeTag::List { base } | TypeTag::Array { base, .. } => format!(
                "global::ProtoPacket.ListRef<{}, {}, {}>",
                self.type_of(base),
                self.ref_type_of(base),
                self.ref_codec_of(base)
            ),
            TypeTag::Set { base } => format!(
                "global::ProtoPacket.SetRef<{}, {}, {}>",
                self.key_type_of(base),
                self.ref_key_type_of(base),
                self.ref_key_codec_of(base)
            ),
            TypeTag::Map { key, value } => format!(
                "global::ProtoPacket.MapRef<{}, {}, {}, {}, {}, {}>",
                self.key_type_of(key),
                self.ref_key_type_of(key),
                self.ref_key_codec_of(key),
                self.type_of(value),
                self.ref_type_of(value),
                self.ref_codec_of(value)
            ),
            TypeTag::Option { base } => self.ref_option_type_of(base),
            _ => self.type_of(type_tag),
        }
    }

    /// Gets the C# type of the refs of the optional values of the `base` type.
    pub(crate) fn ref_option_type_of(&self, base: &TypeTag) -> String {
        if self.is_decoded(base) {
            self.option_type_of(base)
        } else if matches!(base, TypeTag::Option { .. }) {
            format!("global::ProtoPacket.Option<{}>", self.ref_type_of(base))
        } else {
            format!("{}?", self.ref_type_of(base))
        }
    }

    /// Gets the C# type of the refs of the keys of a map or the elements of a set of the `type_tag`.
    pub(crate) fn ref_key_type_of(&self, type_tag: &TypeTag) -> String {
        match type_tag {
            TypeTag::Option { base } if !self.is_decoded(type_tag) => {
                format!("global::ProtoPacket.Option<{}>", self.ref_type_of(base))
            }
            _ if self.is_decoded(type_tag) => self.key_type_of(type_tag),
            _ => self.ref_type_of(type_tag),
        }
    }

    /// Gets the C# ref codec of the `type_tag`.
    pub(crate) fn ref_codec_of(&self, type_tag: &TypeTag) -> String {
        let codecs: &str = Self::CODECS;
        if self.is_decoded(type_tag) {
            return format!(
                "{codecs}.DecodedRefCodec<{}, {}>",
                self.type_of(type_tag),
                self.codec_of(type_tag)
            );
        }
        match type_tag {
            TypeTag::List { base } if !is_byte(base) => {
                self.ref_element_codec("ListRefCodec", base, None)
            }
            TypeTag::Array { len, base } if !is_byte(base) => {
                self.ref_element_codec("ArrayRefCodec", base, Some(len.get()))
            }
            TypeTag::Set { base } => format!(
                "{codecs}.SetRefCodec<{}, {}, {}>",
                self.key_type_of(base),
                self.ref_key_type_of(base),
                self.ref_key_codec_of(base)
            ),
            TypeTag::Map { key, value } => format!(
                "{codecs}.MapRefCodec<{}, {}, {}, {}, {}, {}>",
                self.key_type_of(key),
                self.ref_key_type_of(key),
                self.ref_key_codec_of(key),
                self.type_of(value),
                self.ref_type_of(value),
                self.ref_codec_of(value)
            ),
            TypeTag::Option { base } => self.ref_option_codec_of(base),
            _ => self.codec_of(type_tag),
        }
    }

    /// Gets the C# ref codec of the optional values of the `base` type.
    pub(crate) fn ref_option_codec_of(&self, base: &TypeTag) -> String {
        if self.is_decoded(base) {
            format!(
                "{}.DecodedRefCodec<{}, {}>",
                Self::CODECS,
                self.option_type_of(base),
                self.option_codec_of(base)
            )
        } else if matches!(base, TypeTag::Option { .. }) {
            self.ref_element_codec("OptionRefCodec", base, None)
        } else if matches!(base, TypeTag::General(GeneralType::String)) {
            format!("{}.NullableStringRefCodec", Self::CODECS)
        } else {
            self.ref_element_codec("NullableRefCodec", base, None)
        }
    }

    /// Gets the C# ref codec of the keys of a map or the elements of a set of the `type_tag`.
    ///
    /// # Note
    /// - An optional key is encoded like an optional value.
    fn ref_key_codec_of(&self, type_tag: &TypeTag) -> String {
        match type_tag {
            _ if self.is_decoded(type_tag) => format!(
                "{}.DecodedRefCodec<{}, {}>",
                Self::CODECS,
                self.key_type_of(type_tag),
                self.key_codec_of(type_tag)
            ),
            TypeTag::Option { base } => self.ref_element_codec("OptionRefCodec", base, None),
            _ => self.ref_codec_of(type_tag),
        }
    }

    /// Gets the runtime ref `codec` of the values of the `base` type, with the array length `len`.
    fn ref_element_codec(&self, codec: &str, base: &TypeTag, len: Option<u32>) -> String {
        let mut result: String = format!(
            "{}.{codec}<{}, {}, {}",
            Self::CODECS,
            self.type_of(base),
            self.ref_type_of(base),
            self.ref_codec_of(base)
        );
        if let Some(len) = len {
            result.push_str(", ");
            result.push_str(self.length_of(len).as_str());
        }
        result.push('>');
        result
    }
}

impl CSharpContext {
    //! Builders

    /// Checks if the builders of the `type_tag` are its native values.
    pub(crate) fn is_native_builder(&self, type_tag: &TypeTag) -> bool {
        match type_tag {
            TypeTag::General(_)
            | TypeTag::Integer(_)
            | TypeTag::Float(_)
            | TypeTag::Fixed(_)
            | TypeTag::Probability(_)
            | TypeTag::Time(_) => true,
            TypeTag::Named(_) => self.layout().is_enum(type_tag),
            TypeTag::List { .. } | TypeTag::Array { .. } => false,
            TypeTag::Set { .. } | TypeTag::Map { .. } => false,
            TypeTag::Option { base } => self.is_native_builder(base),
        }
    }

    /// Gets the C# type of the builders of the `type_tag`.
    ///
    /// # Note
    /// - A builder of a struct or a message is a struct, so it is boxed when the schema `is_boxed`.
    /// - A list or an array of `u8` is the memory of its bytes.
    pub(crate) fn builder_type_of(&self, type_tag: &TypeTag, is_boxed: bool) -> String {
        if self.is_native_builder(type_tag) {
            return self.type_of(type_tag);
        }
        match type_tag {
            TypeTag::Named(name) => {
                let builder: String = self.builder_path(name.to_ref());
                if is_boxed && !self.layout().is_variant(type_tag) {
                    format!("global::ProtoPacket.Boxed<{builder}>")
                } else {
                    builder
                }
            }
            TypeTag::List { base } | TypeTag::Array { base, .. } if is_byte(base) => {
                Self::MEMORY.to_string()
            }
            TypeTag::List { base } => format!(
                "global::ProtoPacket.BuildList<{}, {}>",
                self.builder_type_of(base, false),
                self.builder_encoder_of(base, false)
            ),
            TypeTag::Array { len, base } => format!(
                "global::ProtoPacket.BuildArray<{}, {}, {}>",
                self.builder_type_of(base, false),
                self.builder_encoder_of(base, false),
                self.length_of(len.get())
            ),
            TypeTag::Set { base } => format!(
                "global::ProtoPacket.BuildSet<{}, {}>",
                self.key_type_of(base),
                self.key_codec_of(base)
            ),
            TypeTag::Map { key, value } => format!(
                "global::ProtoPacket.BuildMap<{}, {}, {}, {}>",
                self.key_type_of(key),
                self.key_codec_of(key),
                self.builder_type_of(value, false),
                self.builder_encoder_of(value, false)
            ),
            TypeTag::Option { base } => self.builder_option_type_of(base, is_boxed),
            _ => self.type_of(type_tag),
        }
    }

    /// Gets the C# type of the builders of the optional values of the `base` type.
    pub(crate) fn builder_option_type_of(&self, base: &TypeTag, is_boxed: bool) -> String {
        if self.is_native_builder(base) {
            self.option_type_of(base)
        } else if matches!(base, TypeTag::Option { .. }) {
            format!(
                "global::ProtoPacket.Option<{}>",
                self.builder_type_of(base, is_boxed)
            )
        } else {
            format!("{}?", self.builder_type_of(base, is_boxed))
        }
    }

    /// Gets the C# encoder of the builders of the `type_tag`.
    pub(crate) fn builder_encoder_of(&self, type_tag: &TypeTag, is_boxed: bool) -> String {
        let codecs: &str = Self::CODECS;
        if self.is_native_builder(type_tag) {
            return self.codec_of(type_tag);
        }
        match type_tag {
            TypeTag::Named(name) => {
                let builder: String = self.builder_path(name.to_ref());
                if is_boxed && !self.layout().is_variant(type_tag) {
                    format!("{codecs}.BoxedEncoder<{builder}, {builder}>")
                } else {
                    builder
                }
            }
            TypeTag::List { base } if is_byte(base) => format!("{codecs}.BytesEncoder"),
            TypeTag::Array { len, base } if is_byte(base) => {
                format!("{codecs}.ByteArrayEncoder<{}>", self.length_of(len.get()))
            }
            TypeTag::Option { base } => self.builder_option_encoder_of(base, is_boxed),
            _ => self.builder_type_of(type_tag, is_boxed),
        }
    }

    /// Gets the C# encoder of the builders of the optional values of the `base` type.
    pub(crate) fn builder_option_encoder_of(&self, base: &TypeTag, is_boxed: bool) -> String {
        if self.is_native_builder(base) {
            return self.option_codec_of(base);
        }
        let encoder: &str = if matches!(base, TypeTag::Option { .. }) {
            "OptionEncoder"
        } else if self.is_builder_class(base, is_boxed) {
            "NullableEncoder"
        } else {
            "ValueNullableEncoder"
        };
        format!(
            "{}.{encoder}<{}, {}>",
            Self::CODECS,
            self.builder_type_of(base, is_boxed),
            self.builder_encoder_of(base, is_boxed)
        )
    }

    /// Gets the C# builder of the C# native `value` of the `type_tag`.
    ///
    /// # Note
    /// - The locals are named with the `prefix` & the `depth`, so no two are named alike.
    pub(crate) fn builder_of(
        &self,
        type_tag: &TypeTag,
        is_boxed: bool,
        value: &str,
        prefix: &str,
        depth: usize,
    ) -> String {
        if self.is_native_builder(type_tag) {
            return value.to_string();
        }
        let builder: String = self.builder_type_of(type_tag, is_boxed);
        let local: String = format!("{prefix}{depth}");
        match type_tag {
            TypeTag::Named(name) => {
                let from: String = format!("{}.From({value})", self.builder_path(name.to_ref()));
                if is_boxed && !self.layout().is_variant(type_tag) {
                    format!("new {builder}({from})")
                } else {
                    from
                }
            }
            TypeTag::List { base } | TypeTag::Array { base, .. } if is_byte(base) => {
                value.to_string()
            }
            TypeTag::List { base } | TypeTag::Array { base, .. } => {
                if self.is_native_builder(base) {
                    format!("{builder}.Of({value})")
                } else {
                    let element: String = self.builder_of(base, false, &local, prefix, depth + 1);
                    format!("{builder}.Map({value}, static {local} => {element})")
                }
            }
            TypeTag::Set { .. } => format!("{builder}.Of({value})"),
            TypeTag::Map { value: item, .. } => {
                if self.is_native_builder(item) {
                    format!("{builder}.Of({value})")
                } else {
                    let entry: String = format!("{local}.Value");
                    format!(
                        "{builder}.Map({value}, static {local} => {local}.Key, static {local} => {})",
                        self.builder_of(item, false, &entry, prefix, depth + 1)
                    )
                }
            }
            TypeTag::Option { base } if matches!(**base, TypeTag::Option { .. }) => format!(
                "{value}.TryGetValue(out {} {local}) ? new global::ProtoPacket.Option<{}>({}) : \
                 default",
                self.type_of(base),
                self.builder_type_of(base, is_boxed),
                self.builder_of(base, is_boxed, &local, prefix, depth + 1)
            ),
            TypeTag::Option { base } => {
                let present: String = self.builder_of(base, is_boxed, &local, prefix, depth + 1);
                let condition: String = format!("{value} is {{ }} {local}");
                let builder: String = self.builder_type_of(base, is_boxed);
                Self::present_or_null(builder.as_str(), condition.as_str(), present.as_str())
            }
            _ => value.to_string(),
        }
    }

    /// Checks if the C# type of the builders of the `type_tag` is a class.
    fn is_builder_class(&self, type_tag: &TypeTag, is_boxed: bool) -> bool {
        if self.is_native_builder(type_tag) {
            return self.is_class(type_tag);
        }
        match type_tag {
            TypeTag::Named(_) => is_boxed || self.layout().is_variant(type_tag),
            _ => false,
        }
    }
}

impl CSharpContext {
    //! Views

    /// Gets the C# type of the views of the `type_tag`.
    ///
    /// # Note
    /// - A list or an array is a read-only list, & a set or a map is a read-only collection.
    pub(crate) fn view_type_of(&self, type_tag: &TypeTag) -> String {
        if self.is_decoded(type_tag) {
            return self.type_of(type_tag);
        }
        match type_tag {
            TypeTag::Named(name) => self.view_path(name.to_ref()),
            TypeTag::List { base } | TypeTag::Array { base, .. } if is_byte(base) => {
                Self::MEMORY.to_string()
            }
            TypeTag::List { base } | TypeTag::Array { base, .. } => format!(
                "global::System.Collections.Generic.IReadOnlyList<{}>",
                self.view_type_of(base)
            ),
            TypeTag::Set { base } => format!(
                "global::System.Collections.Generic.IReadOnlyCollection<{}>",
                self.view_key_type_of(base)
            ),
            TypeTag::Map { key, value } => format!(
                "global::System.Collections.Generic.IReadOnlyCollection<{}>",
                self.view_pair_type_of(key, value)
            ),
            TypeTag::Option { base } => self.view_option_type_of(base),
            _ => self.type_of(type_tag),
        }
    }

    /// Gets the C# type of the views of the optional values of the `base` type.
    pub(crate) fn view_option_type_of(&self, base: &TypeTag) -> String {
        if self.is_decoded(base) {
            self.option_type_of(base)
        } else if matches!(base, TypeTag::Option { .. }) {
            format!("global::ProtoPacket.Option<{}>", self.view_type_of(base))
        } else {
            format!("{}?", self.view_type_of(base))
        }
    }

    /// Gets the C# type of the views of the keys of a map or the elements of a set of the
    /// `type_tag`.
    pub(crate) fn view_key_type_of(&self, type_tag: &TypeTag) -> String {
        match type_tag {
            TypeTag::Option { base } if !self.is_decoded(type_tag) => {
                format!("global::ProtoPacket.Option<{}>", self.view_type_of(base))
            }
            _ if self.is_decoded(type_tag) => self.key_type_of(type_tag),
            _ => self.view_type_of(type_tag),
        }
    }

    /// Gets the C# type of the views of the entries of a map of the `key` & `value` types.
    pub(crate) fn view_pair_type_of(&self, key: &TypeTag, value: &TypeTag) -> String {
        format!(
            "global::System.Collections.Generic.KeyValuePair<{}, {}>",
            self.view_key_type_of(key),
            self.view_type_of(value)
        )
    }
}
