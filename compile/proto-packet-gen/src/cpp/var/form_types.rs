use crate::cpp::{CppGenerator, ProjectContext};
use proto_packet_tree::{FloatType, GeneralType, IntegerType, QualifiedNameRef, TimeType, TypeTag};

impl CppGenerator {
    //! Constants

    /// The scope of the codecs, in the code out of their namespace. (ex: the forms of a type)
    pub(crate) const CODEC_SCOPE: &str = "proto_packet::codec::";
}

impl CppGenerator {
    //! Form Names

    /// Gets the fully qualified C++ name of the form with the `suffix` of the type with the `name`.
    ///
    /// (ex: `::app::shapes::PointRef`)
    pub(crate) fn form_name(
        &self,
        cx: &ProjectContext,
        name: QualifiedNameRef<'_>,
        suffix: &str,
    ) -> String {
        format!("{}{suffix}", self.qualified_name(cx, name))
    }
}

impl CppGenerator {
    //! Ref Types

    /// Gets the C++ type a ref gives for a value of the `type_tag`.
    ///
    /// # Note
    /// - A string is a `std::string_view`, and a list or an array of `u8` is a span of its bytes.
    /// - A `bigint` is a `proto_packet::BigIntRef` of its bytes.
    /// - A struct, a message or a variant is its ref, and a collection is a view of its elements.
    /// - Any other value is its native value.
    pub(crate) fn ref_type(&self, cx: &ProjectContext, type_tag: &TypeTag) -> String {
        let scope: &str = Self::CODEC_SCOPE;
        match type_tag {
            TypeTag::General(GeneralType::String) => "std::string_view".to_string(),
            TypeTag::General(GeneralType::Bitset) => format!("proto_packet::ListRef<{scope}Bool>"),
            TypeTag::General(GeneralType::BigInt) => "proto_packet::BigIntRef".to_string(),
            TypeTag::Named(name) if !cx.layout().is_enum(type_tag) => {
                self.form_name(cx, name.to_ref(), "Ref")
            }
            TypeTag::List { base } if is_byte(base) => "proto_packet::Bytes".to_string(),
            TypeTag::List { base } | TypeTag::Array { base, .. } if !is_byte(base) => format!(
                "proto_packet::ListRef<{}>",
                self.scoped_codec(cx, base, scope)
            ),
            TypeTag::Array { len, .. } => format!("std::span<const std::uint8_t, {len}>"),
            TypeTag::Set { base } => format!(
                "proto_packet::SetRef<{}>",
                self.scoped_codec(cx, base, scope)
            ),
            TypeTag::Map { key, value } => format!(
                "proto_packet::MapRef<{}, {}>",
                self.scoped_codec(cx, key, scope),
                self.scoped_codec(cx, value, scope)
            ),
            TypeTag::Option { base } => format!("std::optional<{}>", self.ref_type(cx, base)),
            _ => self.native_type(cx, type_tag),
        }
    }

    /// Gets the C++ type a shared view gives for a value of the `type_tag`.
    pub(crate) fn view_type(&self, cx: &ProjectContext, type_tag: &TypeTag) -> String {
        let scope: &str = Self::CODEC_SCOPE;
        match type_tag {
            TypeTag::General(GeneralType::String) => "std::string_view".to_string(),
            TypeTag::General(GeneralType::Bitset) => {
                format!("proto_packet::ListView<{scope}Bool>")
            }
            TypeTag::General(GeneralType::BigInt) => "proto_packet::BigIntRef".to_string(),
            TypeTag::Named(name) if !cx.layout().is_enum(type_tag) => {
                self.form_name(cx, name.to_ref(), "View")
            }
            TypeTag::List { base } if is_byte(base) => "proto_packet::Bytes".to_string(),
            TypeTag::List { base } | TypeTag::Array { base, .. } if !is_byte(base) => format!(
                "proto_packet::ListView<{}>",
                self.scoped_codec(cx, base, scope)
            ),
            TypeTag::Array { len, .. } => format!("std::span<const std::uint8_t, {len}>"),
            TypeTag::Set { base } => format!(
                "proto_packet::SetView<{}>",
                self.scoped_codec(cx, base, scope)
            ),
            TypeTag::Map { key, value } => format!(
                "proto_packet::MapView<{}, {}>",
                self.scoped_codec(cx, key, scope),
                self.scoped_codec(cx, value, scope)
            ),
            TypeTag::Option { base } => format!("std::optional<{}>", self.view_type(cx, base)),
            _ => self.native_type(cx, type_tag),
        }
    }
}

impl CppGenerator {
    //! Builder Types

    /// Gets the C++ type a builder holds for a value of the `type_tag`.
    ///
    /// # Note
    /// - A string is a `std::string_view`, and a list or an array of `u8` is a span of its bytes.
    /// - A `bigint` is a `proto_packet::BigIntRef`, which a `proto_packet::BigInt` converts to.
    /// - A struct, a message or a variant is its builder, unless it is its own builder.
    /// - A list, an array, a set or a map is a range of the builders of its elements.
    /// - An array's size is checked when it is encoded, as a fixed-size span needs a complete type.
    /// - Any other value is its native value.
    pub(crate) fn builder_type(&self, cx: &ProjectContext, type_tag: &TypeTag) -> String {
        match type_tag {
            TypeTag::General(GeneralType::String) => "std::string_view".to_string(),
            TypeTag::General(GeneralType::Bitset) => "proto_packet::build::List<bool>".to_string(),
            TypeTag::General(GeneralType::BigInt) => "proto_packet::BigIntRef".to_string(),
            TypeTag::Named(name)
                if !cx.layout().is_enum(type_tag) && !cx.is_self_built_type(type_tag) =>
            {
                self.form_name(cx, name.to_ref(), "Builder")
            }
            TypeTag::List { base } if is_byte(base) => "proto_packet::Bytes".to_string(),
            TypeTag::Array { len, base } if is_byte(base) => {
                format!("std::span<const std::uint8_t, {len}>")
            }
            TypeTag::List { base } | TypeTag::Array { base, .. } => {
                format!("proto_packet::build::List<{}>", self.builder_type(cx, base))
            }
            TypeTag::Set { base } => {
                format!("proto_packet::build::Set<{}>", self.builder_type(cx, base))
            }
            TypeTag::Map { key, value } => format!(
                "proto_packet::build::Map<{}, {}>",
                self.builder_type(cx, key),
                self.builder_type(cx, value)
            ),
            TypeTag::Option { base } => format!("std::optional<{}>", self.builder_type(cx, base)),
            _ => self.native_type(cx, type_tag),
        }
    }

    /// Gets the C++ type a builder holds for a field or a case of the `type_tag`, which the schema
    /// `is_boxed`.
    ///
    /// # Note
    /// - A boxed struct, message or variant is a reference to its builder, which can hold itself.
    /// - An optional value is boxed as its base type. (see [Self::member_type])
    pub(crate) fn member_builder_type(
        &self,
        cx: &ProjectContext,
        type_tag: &TypeTag,
        is_boxed: bool,
    ) -> String {
        if !cx.layout().is_held_boxed(is_boxed, type_tag) {
            return self.builder_type(cx, type_tag);
        }
        match type_tag {
            TypeTag::Option { base } => {
                format!("std::optional<{}>", self.boxed_builder_type(cx, base))
            }
            _ => self.boxed_builder_type(cx, type_tag),
        }
    }

    /// Gets the C++ type a builder holds for a boxed value of the `type_tag`.
    fn boxed_builder_type(&self, cx: &ProjectContext, type_tag: &TypeTag) -> String {
        match type_tag {
            TypeTag::Named(_) => format!(
                "std::reference_wrapper<const {}>",
                self.builder_type(cx, type_tag)
            ),
            _ => self.builder_type(cx, type_tag),
        }
    }

    /// Gets the default value of a builder's field of the `type_tag`, which the schema `is_boxed`.
    ///
    /// Returns `None` when its type has a default constructor, or has no default.
    ///
    /// # Note
    /// - A number is 0 and an enum is its first case, as in its native type.
    /// - A `u128`, an `i128`, an `f16` and an `f128` have a default constructor that sets them to
    ///   0.
    /// - An array of bytes is a span of a fixed size, which has no default.
    pub(crate) fn builder_default(
        &self,
        cx: &ProjectContext,
        type_tag: &TypeTag,
        is_boxed: bool,
    ) -> Option<String> {
        match type_tag {
            TypeTag::Integer(IntegerType::UnsignedInt128 | IntegerType::SignedInt128) => None,
            TypeTag::General(GeneralType::Boolean | GeneralType::Character)
            | TypeTag::Integer(_)
            | TypeTag::Float(FloatType::Float32 | FloatType::Float64)
            | TypeTag::Time(TimeType::Duration | TimeType::TimeOfDay) => Some("{}".to_string()),
            TypeTag::Named(_) if cx.layout().is_enum(type_tag) => {
                self.default_value(cx, type_tag, is_boxed)
            }
            _ => None,
        }
    }
}

impl CppGenerator {
    //! Setter Types

    /// Gets the C++ type of the value a setter of a field or a case of the `type_tag` takes.
    ///
    /// Returns `None` when the setter takes any source of the value, as a template.
    ///
    /// # Note
    /// - A setter of a number, a text, bytes or an enum takes the value a builder holds.
    /// - Any other setter takes a native value, a builder, a ref or a buf.
    pub(crate) fn setter_type(&self, cx: &ProjectContext, type_tag: &TypeTag) -> Option<String> {
        self.is_simple(cx, type_tag)
            .then(|| self.builder_type(cx, type_tag))
    }

    /// Checks if the `type_tag` is a number, a text, bytes or an enum, or an option of one.
    fn is_simple(&self, cx: &ProjectContext, type_tag: &TypeTag) -> bool {
        match type_tag {
            TypeTag::General(general) => !matches!(general, GeneralType::Bitset),
            TypeTag::Integer(_)
            | TypeTag::Float(_)
            | TypeTag::Fixed(_)
            | TypeTag::Probability(_)
            | TypeTag::Time(_) => true,
            TypeTag::Named(_) => cx.layout().is_enum(type_tag),
            TypeTag::List { base } | TypeTag::Array { base, .. } => is_byte(base),
            TypeTag::Option { base } => self.is_simple(cx, base),
            TypeTag::Set { .. } | TypeTag::Map { .. } => false,
        }
    }
}

/// Checks if the `type_tag` is `u8`, so a list or an array of it is a span of bytes.
fn is_byte(type_tag: &TypeTag) -> bool {
    matches!(type_tag, TypeTag::Integer(IntegerType::UnsignedInt8))
}
