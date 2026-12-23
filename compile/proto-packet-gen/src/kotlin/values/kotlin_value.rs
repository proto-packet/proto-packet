use crate::jvm::{CodecConstants, JvmCodecs, JvmFile, NamedKind};
use crate::kotlin::{KotlinGenerator, KotlinTime, Primitive};
use proto_packet_tree::{GeneralType, IntegerType, TypeTag};

/// How the generated code reads, writes, compares and shows a value of a type.
#[derive(Clone, Debug)]
pub(crate) enum ValueKind {
    /// A value stored as a Kotlin primitive.
    Primitive(Primitive),

    /// A time, stored as its runtime type.
    Time(KotlinTime),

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

impl KotlinGenerator {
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
        if let Some(time) = KotlinTime::of(type_tag) {
            return ValueKind::Time(time);
        }
        match type_tag {
            TypeTag::General(GeneralType::String) => ValueKind::String,
            TypeTag::General(GeneralType::Uuid) => ValueKind::Uuid,
            TypeTag::Integer(IntegerType::UnsignedInt128 | IntegerType::SignedInt128) => {
                ValueKind::Int128
            }
            TypeTag::Named(name) => {
                let kotlin_name: String = file.named(name);
                if file.context().named(name).kind == NamedKind::Enum {
                    ValueKind::Enum(kotlin_name)
                } else {
                    ValueKind::Packet(kotlin_name)
                }
            }
            _ => ValueKind::Codec(self.value_codec(file, constants, hint, type_tag)),
        }
    }

    /// Gets the codec of a value of the `kind`.
    pub(crate) fn kind_codec(
        &self,
        file: &JvmFile<'_>,
        kind: &ValueKind,
        type_tag: &TypeTag,
    ) -> String {
        match kind {
            ValueKind::Codec(codec) => codec.clone(),
            _ => self.codec(file, type_tag),
        }
    }
}

impl KotlinGenerator {
    //! Value Encoding

    /// Gets the statement that writes the stored `value` to the `writer`.
    pub(crate) fn encode_value(&self, kind: &ValueKind, value: &str, writer: &str) -> String {
        match kind {
            ValueKind::Primitive(primitive) => primitive.write(writer, value),
            ValueKind::Time(time) => time.write(writer, value),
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
            ValueKind::Time(time) => Some(time.size()),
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
        slice: [&str; 4],
    ) -> String {
        let [bytes, start, end, levels]: [&str; 4] = slice;
        let read: String = file.rt("codec.Read");
        match kind {
            ValueKind::Primitive(primitive) => primitive.read(file, bytes, start),
            ValueKind::Time(time) => time.read(file, bytes, start),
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

impl KotlinGenerator {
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
            ValueKind::Time(time) => time.write_json(writer, value),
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
            ValueKind::Time(time) => time.read_json(file, reader),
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

impl KotlinGenerator {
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
            ValueKind::Primitive(primitive) => primitive.compare(file, a, b),
            ValueKind::Time(_) | ValueKind::Packet(_) => format!("{a}.compareTo({b})"),
            ValueKind::String => format!("{}.compare({a}, {b})", file.rt("codec.Strings")),
            ValueKind::Enum(_) => format!("{a}.tagNumber().compareTo({b}.tagNumber())"),
            ValueKind::Codec(codec) => format!("{codec}.compare({a}, {b})"),
            ValueKind::Uuid | ValueKind::Int128 => {
                format!("{}.compare({a}, {b})", self.codec(file, type_tag))
            }
        }
    }

    /// Checks if the stored values of the `kind` are equal by `==`.
    ///
    /// # Note
    /// - Floats are equal by their order, so the NaN is equal to itself.
    /// - A codec has its own equality, like floats by their order in a list.
    pub(crate) fn is_equal_by_operator(&self, kind: &ValueKind) -> bool {
        match kind {
            ValueKind::Primitive(primitive) => !primitive.is_float(),
            ValueKind::Codec(_) => false,
            _ => true,
        }
    }

    /// Gets the expression that checks if the non-null stored values `a` and `b` are equal.
    pub(crate) fn equal_values(
        &self,
        file: &JvmFile<'_>,
        kind: &ValueKind,
        a: &str,
        b: &str,
    ) -> String {
        match kind {
            ValueKind::Primitive(primitive) => primitive.equal(file, a, b),
            ValueKind::Codec(codec) => format!("{codec}.equal({a}, {b})"),
            _ => format!("{a} == {b}"),
        }
    }

    /// Gets the expression of the hash code of the non-null stored `value`.
    pub(crate) fn hash_value(&self, kind: &ValueKind, value: &str) -> String {
        match kind {
            ValueKind::Enum(_) => format!("{value}.tagNumber()"),
            ValueKind::Codec(codec) => format!("{codec}.hash({value})"),
            _ => format!("{value}.hashCode()"),
        }
    }

    /// Gets the statement that appends the text of the non-null stored `value` to the `text`.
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
