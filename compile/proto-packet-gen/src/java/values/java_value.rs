use crate::java::{JavaGenerator, Primitive};
use crate::jvm::{CodecConstants, JvmCodecs, JvmFile, NamedKind};
use proto_packet_tree::{GeneralType, IntegerType, TypeTag};

/// How the generated code reads, writes, compares and shows a value of a type.
#[derive(Clone, Debug)]
pub(crate) enum ValueKind {
    /// A value stored as a Java primitive.
    Primitive(Primitive),

    /// A `string`.
    String,

    /// A `uuid`.
    Uuid,

    /// An `u128` or an `i128`.
    Int128,

    /// An enum, by the name the file uses for it.
    Enum(String),

    /// A struct, a message or a variant, by the name the file uses for it.
    Packet(String),

    /// A value of any other type, by the expression of its codec.
    Codec(String),
}

impl JavaGenerator {
    //! Value Kinds

    /// Gets the kind of a value of the `type_tag`.
    ///
    /// # Note
    /// - A codec that isn't a constant is added to the `constants`, named after the `hint`.
    pub(crate) fn value_kind(
        &self,
        file: &JvmFile<'_>,
        constants: &CodecConstants,
        hint: &str,
        type_tag: &TypeTag,
    ) -> ValueKind {
        if let Some(primitive) = Primitive::of(type_tag) {
            return ValueKind::Primitive(primitive);
        }
        match type_tag {
            TypeTag::General(GeneralType::String) => ValueKind::String,
            TypeTag::General(GeneralType::Uuid) => ValueKind::Uuid,
            TypeTag::Integer(IntegerType::UnsignedInt128 | IntegerType::SignedInt128) => {
                ValueKind::Int128
            }
            TypeTag::Named(name) => {
                let java_name: String = file.named(name);
                if file.context().named(name).kind == NamedKind::Enum {
                    ValueKind::Enum(java_name)
                } else {
                    ValueKind::Packet(java_name)
                }
            }
            _ => ValueKind::Codec(self.value_codec(file, constants, hint, type_tag)),
        }
    }
}

impl JavaGenerator {
    //! Value Encoding

    /// Gets the statement that writes the stored `value` to the `writer`.
    pub(crate) fn encode_value(&self, kind: &ValueKind, value: &str, writer: &str) -> String {
        match kind {
            ValueKind::Primitive(primitive) => primitive.write(writer, value),
            ValueKind::String => format!("{writer}.writeString({value})"),
            ValueKind::Uuid => format!("{writer}.writeUuid({value})"),
            ValueKind::Int128 => format!("{writer}.writeInt128({value})"),
            ValueKind::Enum(_) => format!("{writer}.writeShort({value}.tagNumber())"),
            ValueKind::Packet(_) => format!("{value}.encodeTo({writer})"),
            ValueKind::Codec(codec) => format!("{codec}.encode({value}, {writer})"),
        }
    }

    /// Gets the size of every encoding of a value, if the kind tells it.
    ///
    /// # Note
    /// - A struct or a codec checks its own size.
    pub(crate) fn checked_size(&self, kind: &ValueKind) -> Option<usize> {
        match kind {
            ValueKind::Primitive(primitive) => Some(primitive.size()),
            ValueKind::Uuid | ValueKind::Int128 => Some(16),
            ValueKind::Enum(_) => Some(2),
            ValueKind::String | ValueKind::Packet(_) | ValueKind::Codec(_) => None,
        }
    }

    /// Gets the expression that reads the stored value from the `bytes`.
    ///
    /// # Note
    /// - A value of a known size is read at the `start`, and the caller checks the size.
    /// - The `levels` are the levels left for the value.
    pub(crate) fn decode_value(
        &self,
        file: &JvmFile<'_>,
        kind: &ValueKind,
        bytes: &str,
        start: &str,
        end: &str,
        levels: &str,
    ) -> String {
        let read: String = file.rt("codec.Read");
        match kind {
            ValueKind::Primitive(primitive) => primitive.read(file, bytes, start),
            ValueKind::String => format!("{read}.string({bytes}, {start}, {end})"),
            ValueKind::Uuid => format!("{read}.uuid({bytes}, {start})"),
            ValueKind::Int128 => format!("{read}.u128({bytes}, {start})"),
            ValueKind::Enum(name) => {
                format!("{name}.fromTagNumber({read}.enumTag({bytes}, {start}))")
            }
            ValueKind::Packet(name) => format!("{name}.decode({bytes}, {start}, {end}, {levels})"),
            ValueKind::Codec(codec) => {
                format!("{codec}.decode({bytes}, {start}, {end}, {levels})")
            }
        }
    }
}

impl JavaGenerator {
    //! Value JSON

    /// Gets the statement that writes the JSON of the stored `value` to the `writer`.
    pub(crate) fn write_json_value(
        &self,
        file: &JvmFile<'_>,
        kind: &ValueKind,
        type_tag: &TypeTag,
        value: &str,
        writer: &str,
    ) -> String {
        match kind {
            ValueKind::Primitive(primitive) => primitive.write_json(file, writer, value),
            ValueKind::String => format!("{writer}.value({value})"),
            ValueKind::Enum(_) | ValueKind::Packet(_) => format!("{value}.writeJson({writer})"),
            ValueKind::Codec(codec) => format!("{codec}.writeJson({value}, {writer})"),
            ValueKind::Uuid | ValueKind::Int128 => {
                format!(
                    "{}.writeJson({value}, {writer})",
                    self.codec(file, type_tag)
                )
            }
        }
    }

    /// Gets the expression that reads the stored value from the JSON of the `reader`.
    pub(crate) fn read_json_value(
        &self,
        file: &JvmFile<'_>,
        kind: &ValueKind,
        type_tag: &TypeTag,
        reader: &str,
    ) -> String {
        match kind {
            ValueKind::Primitive(primitive) => primitive.read_json(file, reader),
            ValueKind::String => format!("{reader}.nextString()"),
            ValueKind::Enum(name) | ValueKind::Packet(name) => {
                format!("{name}.readJson({reader})")
            }
            ValueKind::Codec(codec) => format!("{codec}.readJson({reader})"),
            ValueKind::Uuid | ValueKind::Int128 => {
                format!("{}.readJson({reader})", self.codec(file, type_tag))
            }
        }
    }
}

impl JavaGenerator {
    //! Value Order

    /// Gets the expression that compares the stored values `a` and `b`.
    pub(crate) fn compare_values(
        &self,
        file: &JvmFile<'_>,
        kind: &ValueKind,
        type_tag: &TypeTag,
        a: &str,
        b: &str,
    ) -> String {
        match kind {
            ValueKind::Primitive(primitive) => primitive.compare(a, b),
            ValueKind::String => format!("{}.compare({a}, {b})", file.rt("codec.Strings")),
            ValueKind::Enum(_) => format!("Integer.compare({a}.tagNumber(), {b}.tagNumber())"),
            ValueKind::Packet(_) => format!("{a}.compareTo({b})"),
            ValueKind::Codec(codec) => format!("{codec}.compare({a}, {b})"),
            ValueKind::Uuid | ValueKind::Int128 => {
                format!("{}.compare({a}, {b})", self.codec(file, type_tag))
            }
        }
    }

    /// Gets the expression of the length of the encoding of the stored `value`.
    pub(crate) fn encoded_length(
        &self,
        file: &JvmFile<'_>,
        kind: &ValueKind,
        type_tag: &TypeTag,
        value: &str,
    ) -> String {
        match kind {
            ValueKind::Primitive(primitive) => primitive.size().to_string(),
            ValueKind::Uuid | ValueKind::Int128 => "16".to_string(),
            ValueKind::Enum(_) => "2".to_string(),
            _ => format!(
                "{}.encodedLength({value})",
                self.kind_codec(file, kind, type_tag)
            ),
        }
    }

    /// Gets the expression that compares the encodings of the stored values `a` and `b`.
    ///
    /// # Note
    /// - The encodings are compared by their unsigned bytes, as a message orders its fields.
    pub(crate) fn compare_encoded(
        &self,
        file: &JvmFile<'_>,
        kind: &ValueKind,
        type_tag: &TypeTag,
        a: &str,
        b: &str,
    ) -> String {
        let messages: String = file.rt("codec.Messages");
        match kind {
            ValueKind::Primitive(primitive) => format!(
                "{messages}.compareLittleEndian({}, {}, {})",
                primitive.bits(a),
                primitive.bits(b),
                primitive.size()
            ),
            ValueKind::Enum(_) => {
                format!("{messages}.compareTags({a}.tagNumber(), {b}.tagNumber())")
            }
            _ => format!(
                "{}.compareEncoded({a}, {b})",
                self.kind_codec(file, kind, type_tag)
            ),
        }
    }

    /// Gets the expression that checks if the stored values `a` and `b` are equal.
    pub(crate) fn equal_values(&self, kind: &ValueKind, a: &str, b: &str) -> String {
        match kind {
            ValueKind::Primitive(primitive) => primitive.equal(a, b),
            ValueKind::Enum(_) => format!("{a}.tagNumber() == {b}.tagNumber()"),
            ValueKind::Codec(codec) => format!("{codec}.equal({a}, {b})"),
            _ => format!("{a}.equals({b})"),
        }
    }

    /// Gets the expression of the hash code of the stored `value`.
    pub(crate) fn hash_value(&self, kind: &ValueKind, value: &str) -> String {
        match kind {
            ValueKind::Primitive(primitive) => primitive.hash(value),
            ValueKind::Enum(_) => format!("{value}.tagNumber()"),
            ValueKind::Codec(codec) => format!("{codec}.hash({value})"),
            _ => format!("{value}.hashCode()"),
        }
    }

    /// Gets the statement that appends the text of the stored `value` to the `text`.
    pub(crate) fn format_value(
        &self,
        file: &JvmFile<'_>,
        kind: &ValueKind,
        value: &str,
        text: &str,
    ) -> String {
        match kind {
            ValueKind::Primitive(primitive) => {
                format!("{text}.append({})", primitive.text(file, value))
            }
            ValueKind::Codec(codec) => format!("{codec}.format({value}, {text})"),
            _ => format!("{text}.append({value})"),
        }
    }
}
