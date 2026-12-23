use crate::jvm::{probability_class, probability_codec};
use crate::kotlin::{KotlinFile, KotlinGenerator, KotlinTime, Primitive};
use proto_packet_tree::{FloatType, GeneralType, IntegerType, TypeTag};

/// A list type that stores its elements without boxing.
#[derive(Copy, Clone, Debug)]
pub(crate) struct PrimitiveList {
    /// The name of the runtime list type.
    pub(crate) class: &'static str,

    /// The name of the codec of a list in `Lists`.
    pub(crate) list_codec: &'static str,

    /// The name of the function in `Lists` that creates the codec of an array.
    pub(crate) array_codec: &'static str,
}

impl KotlinGenerator {
    //! Constants

    /// The runtime package.
    pub(crate) const RUNTIME: &'static str = "io.github.protopacket";
}

impl KotlinGenerator {
    //! Kotlin Types

    /// Gets the Kotlin type of a stored value of the `type_tag`.
    ///
    /// # Note
    /// - A list, a set or a map is the runtime's immutable type, which is a Kotlin one.
    /// - An optional value inside another value is an `Optional`, like the runtime's codecs.
    pub(crate) fn ref_type(&self, file: &KotlinFile, type_tag: &TypeTag) -> String {
        if let Some(primitive) = Primitive::of(type_tag) {
            return primitive.kotlin_type(file);
        }
        if let Some(time) = KotlinTime::of(type_tag) {
            return time.kotlin_type(file);
        }
        match type_tag {
            TypeTag::General(GeneralType::Uuid) => file.util("UUID"),
            TypeTag::General(GeneralType::String) => file.kt("String"),
            TypeTag::General(GeneralType::Bitset) => file.rt("types.Bitset"),
            TypeTag::General(GeneralType::BigInt) => file.name("java.math.BigInteger"),
            TypeTag::Integer(_) => file.rt("types.Int128"),
            TypeTag::Float(FloatType::Float16) => file.rt("types.Float16"),
            TypeTag::Float(FloatType::Float128) => file.rt("types.Float128"),
            TypeTag::Fixed(_) => file.name("java.math.BigDecimal"),
            TypeTag::Probability(probability) => {
                file.rt(format!("types.{}", probability_class(*probability)).as_str())
            }
            TypeTag::Named(name) => file.named(name),
            TypeTag::List { base } | TypeTag::Array { base, .. } => {
                match self.primitive_list(base) {
                    Some(list) => file.rt(format!("types.{}", list.class).as_str()),
                    None => format!("{}<{}>", self.kt_list(file), self.ref_type(file, base)),
                }
            }
            TypeTag::Set { base } => {
                format!("{}<{}>", file.util("SortedSet"), self.ref_type(file, base))
            }
            TypeTag::Map { key, value } => format!(
                "{}<{}, {}>",
                file.util("SortedMap"),
                self.ref_type(file, key),
                self.ref_type(file, value)
            ),
            TypeTag::Option { base } => {
                format!("{}<{}>", file.util("Optional"), self.ref_type(file, base))
            }
            _ => unreachable!("a primitive or a time has its own type"),
        }
    }

    /// Gets the Kotlin type of a parameter a stored value of the `type_tag` is created from.
    ///
    /// # Note
    /// - A list, a set or a map is any Kotlin one, which the constructor copies.
    pub(crate) fn param_type(&self, file: &KotlinFile, type_tag: &TypeTag) -> String {
        match type_tag {
            TypeTag::List { base } | TypeTag::Array { base, .. } => {
                format!("{}<{}>", self.kt_list(file), self.ref_type(file, base))
            }
            TypeTag::Set { base } => format!(
                "{}<{}>",
                file.name("kotlin.collections.Set"),
                self.ref_type(file, base)
            ),
            TypeTag::Map { key, value } => format!(
                "{}<{}, {}>",
                file.name("kotlin.collections.Map"),
                self.ref_type(file, key),
                self.ref_type(file, value)
            ),
            _ => self.ref_type(file, type_tag),
        }
    }

    /// Gets the name of the Kotlin list type.
    pub(crate) fn kt_list(&self, file: &KotlinFile) -> String {
        file.name("kotlin.collections.List")
    }

    /// Gets the list type that stores elements of the `base` type without boxing.
    pub(crate) fn primitive_list(&self, base: &TypeTag) -> Option<PrimitiveList> {
        let (class, list_codec, array_codec): (&str, &str, &str) = match Primitive::of(base)? {
            Primitive::Bool => ("BooleanList", "BOOL_LIST", "boolList"),
            Primitive::U8 => ("ByteList", "U8_LIST", "u8List"),
            Primitive::I8 => ("ByteList", "I8_LIST", "i8List"),
            Primitive::U16 => ("ShortList", "U16_LIST", "u16List"),
            Primitive::I16 => ("ShortList", "I16_LIST", "i16List"),
            Primitive::U32 => ("IntList", "U32_LIST", "u32List"),
            Primitive::I32 => ("IntList", "I32_LIST", "i32List"),
            Primitive::Char => ("IntList", "CHAR_LIST", "charList"),
            Primitive::U64 => ("LongList", "U64_LIST", "u64List"),
            Primitive::I64 => ("LongList", "I64_LIST", "i64List"),
            Primitive::F32 => ("FloatList", "F32_LIST", "f32List"),
            Primitive::F64 => ("DoubleList", "F64_LIST", "f64List"),
        };
        Some(PrimitiveList {
            class,
            list_codec,
            array_codec,
        })
    }
}

impl KotlinGenerator {
    //! Codecs

    /// Gets the expression of the codec of the values of the `type_tag`.
    pub(crate) fn codec(&self, file: &KotlinFile, type_tag: &TypeTag) -> String {
        let scalars: String = file.rt("codec.Scalars");
        if let Some(primitive) = Primitive::of(type_tag) {
            return format!("{scalars}.{}", primitive.codec_name());
        }
        if let Some(time) = KotlinTime::of(type_tag) {
            return format!("{scalars}.{}", time.codec_name());
        }
        let containers: String = file.rt("codec.Containers");
        match type_tag {
            TypeTag::General(GeneralType::Uuid) => format!("{scalars}.UUID_CODEC"),
            TypeTag::General(GeneralType::String) => format!("{scalars}.STRING"),
            TypeTag::General(GeneralType::Bitset) => format!("{scalars}.BITSET"),
            TypeTag::General(GeneralType::BigInt) => format!("{scalars}.BIG_INT"),
            TypeTag::Integer(IntegerType::UnsignedInt128) => format!("{scalars}.U128"),
            TypeTag::Integer(_) => format!("{scalars}.I128"),
            TypeTag::Float(FloatType::Float16) => format!("{scalars}.F16"),
            TypeTag::Float(FloatType::Float128) => format!("{scalars}.F128"),
            TypeTag::Fixed(fixed) => {
                format!("{scalars}.fixed({}, {})", fixed.precision(), fixed.scale())
            }
            TypeTag::Probability(probability) => {
                format!("{scalars}.{}", probability_codec(*probability))
            }
            TypeTag::Named(name) => format!("{}.{}", file.named(name), Self::CODEC_FIELD),
            TypeTag::List { base } => match self.primitive_list(base) {
                Some(list) => format!("{}.{}", file.rt("codec.Lists"), list.list_codec),
                None => format!("{containers}.list({})", self.codec(file, base)),
            },
            TypeTag::Array { len, base } => match self.primitive_list(base) {
                Some(list) => format!("{}.{}({len})", file.rt("codec.Lists"), list.array_codec),
                None => format!("{containers}.array({}, {len})", self.codec(file, base)),
            },
            TypeTag::Set { base } => format!("{containers}.set({})", self.codec(file, base)),
            TypeTag::Map { key, value } => format!(
                "{containers}.map({}, {})",
                self.codec(file, key),
                self.codec(file, value)
            ),
            TypeTag::Option { base } => {
                format!("{containers}.option({})", self.codec(file, base))
            }
            _ => unreachable!("a primitive or a time has a codec in `Scalars`"),
        }
    }

    /// Checks if the codec of the `type_tag` is a constant of a named type or of the runtime.
    ///
    /// # Note
    /// - Any other codec is created once, in a constant of the generated type.
    pub(crate) fn is_constant_codec(&self, type_tag: &TypeTag) -> bool {
        match type_tag {
            TypeTag::List { base } => self.primitive_list(base).is_some(),
            TypeTag::Array { .. } | TypeTag::Set { .. } | TypeTag::Map { .. } => false,
            TypeTag::Option { .. } => false,
            _ => true,
        }
    }
}

impl KotlinGenerator {
    //! Normalization

    /// Checks if a parameter of the `type_tag` is converted to its stored value.
    pub(crate) fn is_converted(&self, type_tag: &TypeTag) -> bool {
        matches!(
            type_tag,
            TypeTag::Float(FloatType::Float32 | FloatType::Float64)
                | TypeTag::Fixed(_)
                | TypeTag::List { .. }
                | TypeTag::Array { .. }
                | TypeTag::Set { .. }
                | TypeTag::Map { .. }
        ) || matches!(type_tag, TypeTag::Option { base } if self.contains_fixed(base))
    }

    /// Gets the stored value of the non-null `value` of the parameter type of the `type_tag`.
    ///
    /// # Note
    /// - A float is normalized, so `-0.0` is `0.0` and each NaN is the same.
    /// - A decimal is checked and given the scale of its type, including in collections.
    /// - A list, a set or a map is copied to an immutable one, in the order of its type.
    /// - The length of an array is checked.
    /// - The `codec` gets the expression of the codec of an element or of a key.
    pub(crate) fn stored_value<C>(
        &self,
        file: &KotlinFile,
        type_tag: &TypeTag,
        value: &str,
        codec: C,
    ) -> String
    where
        C: Fn(&TypeTag) -> String,
    {
        let containers: String = file.rt("codec.Containers");
        match type_tag {
            TypeTag::Float(FloatType::Float32 | FloatType::Float64) => {
                format!("{}.normalize({value})", file.rt("codec.Floats"))
            }
            TypeTag::Fixed(fixed) => format!(
                "{}.check({value}, {}, {})",
                file.rt("codec.Fixeds"),
                fixed.precision(),
                fixed.scale()
            ),
            TypeTag::List { base } => match self.primitive_list(base) {
                Some(list) => format!("{}.copyOf({value})", self.list_class(file, list)),
                None => match self.fixed_checker(file, base, &codec) {
                    Some(check) => format!("{containers}.copyList({value}, {check})"),
                    None => format!("{containers}.copyList({value})"),
                },
            },
            TypeTag::Array { len, base } => match self.primitive_list(base) {
                Some(list) => format!(
                    "{containers}.checkArray({}.copyOf({value}), {len})",
                    self.list_class(file, list)
                ),
                None => match self.fixed_checker(file, base, &codec) {
                    Some(check) => format!("{containers}.copyArray({value}, {len}, {check})"),
                    None => format!("{containers}.copyArray({value}, {len})"),
                },
            },
            TypeTag::Set { base } => match self.fixed_checker(file, base, &codec) {
                Some(check) => format!("{containers}.copySet({value}, {}, {check})", codec(base)),
                None => format!("{containers}.copySet({value}, {})", codec(base)),
            },
            TypeTag::Map { key, value: val } => {
                let check_key: Option<String> = self.fixed_checker(file, key, &codec);
                let check_value: Option<String> = self.fixed_checker(file, val, &codec);
                if check_key.is_some() || check_value.is_some() {
                    format!(
                        "{containers}.copyMap({value}, {}, {}, {})",
                        codec(key),
                        check_key.as_deref().unwrap_or("null"),
                        check_value.as_deref().unwrap_or("null")
                    )
                } else {
                    format!("{containers}.copyMap({value}, {})", codec(key))
                }
            }
            TypeTag::Option { base } => match self.fixed_checker(file, base, &codec) {
                Some(check) => format!("{containers}.copyOption({value}, {check})"),
                None => value.to_string(),
            },
            _ => value.to_string(),
        }
    }

    /// Checks if the `type_tag` is a decimal or a container holding one.
    fn contains_fixed(&self, type_tag: &TypeTag) -> bool {
        match type_tag {
            TypeTag::Fixed(_) => true,
            TypeTag::List { base }
            | TypeTag::Array { base, .. }
            | TypeTag::Set { base }
            | TypeTag::Option { base } => self.contains_fixed(base),
            TypeTag::Map { key, value } => self.contains_fixed(key) || self.contains_fixed(value),
            _ => false,
        }
    }

    /// Gets the `UnaryOperator` expression that checks decimals in values of the `type_tag`.
    fn fixed_checker<C>(&self, file: &KotlinFile, type_tag: &TypeTag, codec: &C) -> Option<String>
    where
        C: Fn(&TypeTag) -> String,
    {
        let containers: String = file.rt("codec.Containers");
        match type_tag {
            TypeTag::Fixed(fixed) => Some(format!(
                "{}.checker({}, {})",
                file.rt("codec.Fixeds"),
                fixed.precision(),
                fixed.scale()
            )),
            TypeTag::List { base } => {
                let check: String = self.fixed_checker(file, base, codec)?;
                Some(format!("{containers}.listChecker({check})"))
            }
            TypeTag::Array { len, base } => {
                let check: String = self.fixed_checker(file, base, codec)?;
                Some(format!("{containers}.arrayChecker({len}, {check})"))
            }
            TypeTag::Set { base } => {
                let check: String = self.fixed_checker(file, base, codec)?;
                Some(format!("{containers}.setChecker({}, {check})", codec(base)))
            }
            TypeTag::Map { key, value } => {
                let check_key: Option<String> = self.fixed_checker(file, key, codec);
                let check_value: Option<String> = self.fixed_checker(file, value, codec);
                if check_key.is_none() && check_value.is_none() {
                    return None;
                }
                Some(format!(
                    "{containers}.mapChecker({}, {}, {})",
                    codec(key),
                    check_key.as_deref().unwrap_or("null"),
                    check_value.as_deref().unwrap_or("null")
                ))
            }
            TypeTag::Option { base } => {
                let check: String = self.fixed_checker(file, base, codec)?;
                Some(format!("{containers}.optionChecker({check})"))
            }
            _ => None,
        }
    }

    /// Gets the name of the runtime type of the primitive `list`.
    fn list_class(&self, file: &KotlinFile, list: PrimitiveList) -> String {
        file.rt(format!("types.{}", list.class).as_str())
    }
}
