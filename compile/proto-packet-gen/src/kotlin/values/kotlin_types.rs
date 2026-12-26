use crate::jvm::{JvmCodecs, JvmFile, JvmTypes, PrimitiveList};
use crate::kotlin::{KotlinGenerator, KotlinTime, Primitive};
use proto_packet_tree::{FloatType, GeneralType, IntegerType, TypeTag};

impl JvmTypes for KotlinGenerator {
    const COLLECTIONS: &'static str = "kotlin.collections";

    fn scalar_type(&self, file: &JvmFile<'_>, type_tag: &TypeTag) -> Option<String> {
        if let Some(time) = KotlinTime::of(type_tag) {
            return Some(time.kotlin_type(file));
        }
        match type_tag {
            TypeTag::General(GeneralType::String) => Some(file.kt("String")),
            _ => Primitive::of(type_tag).map(|primitive: Primitive| primitive.kotlin_type(file)),
        }
    }

    fn primitive_list(&self, base: &TypeTag) -> Option<PrimitiveList> {
        let mut list: PrimitiveList = PrimitiveList::of(base)?;
        list.class = match base {
            TypeTag::Integer(IntegerType::UnsignedInt16) => "unsigned.UShortList",
            TypeTag::Integer(IntegerType::UnsignedInt32) => "unsigned.UIntList",
            TypeTag::Integer(IntegerType::UnsignedInt64) => "unsigned.ULongList",
            _ => return Some(list),
        };
        list.codecs = Self::UNSIGNED_CODECS;
        Some(list)
    }
}

impl JvmCodecs for KotlinGenerator {
    const LAYOUT: &'static str = "codec.Encoder";

    fn scalar_codecs(&self, type_tag: &TypeTag) -> &'static str {
        match type_tag {
            TypeTag::Integer(
                IntegerType::UnsignedInt8
                | IntegerType::UnsignedInt16
                | IntegerType::UnsignedInt32
                | IntegerType::UnsignedInt64,
            ) => Self::UNSIGNED_CODECS,
            _ => "codec.Scalars",
        }
    }

    fn scalar_view(
        &self,
        file: &JvmFile<'_>,
        type_tag: &TypeTag,
        bytes: &str,
        offset: &str,
    ) -> Option<String> {
        if let Some(time) = KotlinTime::of(type_tag) {
            return Some(time.read(file, bytes, offset));
        }
        Primitive::of(type_tag).map(|primitive: Primitive| primitive.read(file, bytes, offset))
    }
}

impl KotlinGenerator {
    //! Kotlin Types

    /// The path of the runtime type that has the codecs of the unsigned types of Kotlin.
    const UNSIGNED_CODECS: &'static str = "unsigned.Unsigned";

    /// Gets the type of an element of a list or an array of the `base` type.
    ///
    /// # Note
    /// - A list of `u8` is a `ByteList`, whose elements are of the type `Byte`.
    pub(crate) fn element_type<'a>(&self, base: &'a TypeTag) -> &'a TypeTag {
        match base {
            TypeTag::Integer(IntegerType::UnsignedInt8) => {
                &TypeTag::Integer(IntegerType::SignedInt8)
            }
            _ => base,
        }
    }

    /// Gets the Kotlin type of a parameter a stored value of the `type_tag` is created from.
    ///
    /// # Note
    /// - A list, a set or a map is any Kotlin one, which the constructor copies.
    pub(crate) fn param_type(&self, file: &JvmFile<'_>, type_tag: &TypeTag) -> String {
        match type_tag {
            TypeTag::List { base } | TypeTag::Array { base, .. } => {
                format!(
                    "{}<{}>",
                    self.collection(file, "List"),
                    self.ref_type(file, self.element_type(base))
                )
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
        file: &JvmFile<'_>,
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

    /// Gets the name of the runtime type of the primitive `list`.
    fn list_class(&self, file: &JvmFile<'_>, list: PrimitiveList) -> String {
        file.rt(list.class)
    }
}
