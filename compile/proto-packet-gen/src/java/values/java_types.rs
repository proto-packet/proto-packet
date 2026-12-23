use crate::java::{JavaFile, JavaGenerator, Primitive};
use crate::jvm::{probability_class, probability_codec};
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

impl JavaGenerator {
    //! Constants

    /// The runtime package.
    pub(crate) const RUNTIME: &'static str = "io.github.protopacket";
}

impl JavaGenerator {
    //! Java Types

    /// Gets the Java type of a value of the `type_tag`.
    ///
    /// # Note
    /// - A value stored as a primitive is that primitive, or the runtime type of a time.
    pub(crate) fn value_type(&self, file: &JavaFile, type_tag: &TypeTag) -> String {
        match Primitive::of(type_tag) {
            Some(primitive) => primitive.value_type(file),
            None => self.ref_type(file, type_tag),
        }
    }

    /// Gets the Java type of a parameter a value of the `type_tag` is given by.
    ///
    /// # Note
    /// - A set or a map is any set or map, which the setter copies in the order of its type.
    pub(crate) fn param_type(&self, file: &JavaFile, type_tag: &TypeTag) -> String {
        match type_tag {
            TypeTag::Set { base } => format!("{}<{}>", file.util("Set"), self.ref_type(file, base)),
            TypeTag::Map { key, value } => format!(
                "{}<{}, {}>",
                file.util("Map"),
                self.ref_type(file, key),
                self.ref_type(file, value)
            ),
            _ => self.value_type(file, type_tag),
        }
    }

    /// Gets the Java reference type of a value of the `type_tag`, for a type argument.
    pub(crate) fn ref_type(&self, file: &JavaFile, type_tag: &TypeTag) -> String {
        if let Some(primitive) = Primitive::of(type_tag) {
            return primitive.boxed(file);
        }
        match type_tag {
            TypeTag::General(GeneralType::Uuid) => file.util("UUID"),
            TypeTag::General(GeneralType::String) => "String".to_string(),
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
                    None => format!("{}<{}>", file.util("List"), self.ref_type(file, base)),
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
            _ => unreachable!("a primitive type is stored as a primitive"),
        }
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
            _ => return None,
        };
        Some(PrimitiveList {
            class,
            list_codec,
            array_codec,
        })
    }
}

impl JavaGenerator {
    //! Codecs

    /// Gets the expression of the codec of the values of the `type_tag`.
    pub(crate) fn codec(&self, file: &JavaFile, type_tag: &TypeTag) -> String {
        if let Some(primitive) = Primitive::of(type_tag) {
            return primitive.codec(file);
        }
        let scalars: String = file.rt("codec.Scalars");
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
                None => format!(
                    "{}.list({})",
                    file.rt("codec.Containers"),
                    self.codec(file, base)
                ),
            },
            TypeTag::Array { len, base } => match self.primitive_list(base) {
                Some(list) => format!("{}.{}({len})", file.rt("codec.Lists"), list.array_codec),
                None => format!(
                    "{}.array({}, {len})",
                    file.rt("codec.Containers"),
                    self.codec(file, base)
                ),
            },
            TypeTag::Set { base } => format!(
                "{}.set({})",
                file.rt("codec.Containers"),
                self.codec(file, base)
            ),
            TypeTag::Map { key, value } => format!(
                "{}.map({}, {})",
                file.rt("codec.Containers"),
                self.codec(file, key),
                self.codec(file, value)
            ),
            TypeTag::Option { base } => format!(
                "{}.option({})",
                file.rt("codec.Containers"),
                self.codec(file, base)
            ),
            _ => unreachable!("a primitive type is stored as a primitive"),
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

impl JavaGenerator {
    //! Setters

    /// Gets the expression of the stored value of the non-null `value` a setter is given.
    ///
    /// # Note
    /// - A list, a set or a map is copied to an immutable one, in the order of its type.
    /// - The length of an array is checked.
    /// - A decimal is checked and given the scale of its type, including in collections.
    pub(crate) fn stored_ref(&self, file: &JavaFile, type_tag: &TypeTag, value: &str) -> String {
        let containers: String = file.rt("codec.Containers");
        match type_tag {
            TypeTag::List { base } if self.primitive_list(base).is_none() => {
                match self.fixed_checker(file, base) {
                    Some(check) => format!("{containers}.copyList({value}, {check})"),
                    None => format!("{containers}.copyList({value})"),
                }
            }
            TypeTag::Array { len, base } => match self.primitive_list(base) {
                Some(_) => format!("{containers}.checkArray({value}, {len})"),
                None => match self.fixed_checker(file, base) {
                    Some(check) => format!("{containers}.copyArray({value}, {len}, {check})"),
                    None => format!("{containers}.copyArray({value}, {len})"),
                },
            },
            TypeTag::Set { base } => match self.fixed_checker(file, base) {
                Some(check) => format!(
                    "{containers}.copySet({value}, {}, {check})",
                    self.codec(file, base)
                ),
                None => format!("{containers}.copySet({value}, {})", self.codec(file, base)),
            },
            TypeTag::Map { key, value: val } => {
                let check_key: Option<String> = self.fixed_checker(file, key);
                let check_value: Option<String> = self.fixed_checker(file, val);
                if check_key.is_some() || check_value.is_some() {
                    format!(
                        "{containers}.copyMap({value}, {}, {}, {})",
                        self.codec(file, key),
                        check_key.as_deref().unwrap_or("null"),
                        check_value.as_deref().unwrap_or("null")
                    )
                } else {
                    format!("{containers}.copyMap({value}, {})", self.codec(file, key))
                }
            }
            TypeTag::Option { base } => match self.fixed_checker(file, base) {
                Some(check) => format!("{containers}.copyOption({value}, {check})"),
                None => format!("{}.requireNonNull({value})", file.util("Objects")),
            },
            TypeTag::Fixed(fixed) => format!(
                "{}.check({value}, {}, {})",
                file.rt("codec.Fixeds"),
                fixed.precision(),
                fixed.scale()
            ),
            _ => format!("{}.requireNonNull({value})", file.util("Objects")),
        }
    }

    /// Gets the checked expression of an element `value` of a native collection setter.
    pub(crate) fn checked_element(
        &self,
        file: &JavaFile,
        type_tag: &TypeTag,
        value: &str,
    ) -> String {
        if self.contains_fixed(type_tag) {
            self.stored_ref(file, type_tag, value)
        } else {
            value.to_string()
        }
    }

    /// Checks if the `type_tag` is a decimal or a container holding one.
    pub(crate) fn contains_fixed(&self, type_tag: &TypeTag) -> bool {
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
    fn fixed_checker(&self, file: &JavaFile, type_tag: &TypeTag) -> Option<String> {
        let containers: String = file.rt("codec.Containers");
        match type_tag {
            TypeTag::Fixed(fixed) => Some(format!(
                "{}.checker({}, {})",
                file.rt("codec.Fixeds"),
                fixed.precision(),
                fixed.scale()
            )),
            TypeTag::List { base } => {
                let check: String = self.fixed_checker(file, base)?;
                Some(format!("{containers}.listChecker({check})"))
            }
            TypeTag::Array { len, base } => {
                let check: String = self.fixed_checker(file, base)?;
                Some(format!("{containers}.arrayChecker({len}, {check})"))
            }
            TypeTag::Set { base } => {
                let check: String = self.fixed_checker(file, base)?;
                Some(format!(
                    "{containers}.setChecker({}, {check})",
                    self.codec(file, base)
                ))
            }
            TypeTag::Map { key, value } => {
                let check_key: Option<String> = self.fixed_checker(file, key);
                let check_value: Option<String> = self.fixed_checker(file, value);
                if check_key.is_none() && check_value.is_none() {
                    return None;
                }
                Some(format!(
                    "{containers}.mapChecker({}, {}, {})",
                    self.codec(file, key),
                    check_key.as_deref().unwrap_or("null"),
                    check_value.as_deref().unwrap_or("null")
                ))
            }
            TypeTag::Option { base } => {
                let check: String = self.fixed_checker(file, base)?;
                Some(format!("{containers}.optionChecker({check})"))
            }
            _ => None,
        }
    }
}
