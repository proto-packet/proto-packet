use crate::jvm::{Form, JvmFile, JvmGenerator, NamedKind, PrimitiveList, probability_class};
use proto_packet_tree::{FloatType, GeneralType, IntegerType, TypeTag};

/// The types a JVM generator stores and shows values as.
pub(crate) trait JvmTypes: JvmGenerator {
    /// The package of the collections. (ex: `java.util`)
    const COLLECTIONS: &'static str;

    /// Gets the type of a value the language has a type for, for a type argument. (ex: `Integer`)
    ///
    /// # Note
    /// - It is a value stored as a primitive, a time or a `string`.
    fn scalar_type(&self, file: &JvmFile<'_>, type_tag: &TypeTag) -> Option<String>;

    /// Gets the list type that stores elements of the `base` type without boxing.
    fn primitive_list(&self, base: &TypeTag) -> Option<PrimitiveList> {
        PrimitiveList::of(base)
    }

    /// Gets the name of the collection with the `name`. (ex: `List`)
    fn collection(&self, file: &JvmFile<'_>, name: &str) -> String {
        file.name(format!("{}.{name}", Self::COLLECTIONS).as_str())
    }

    /// Checks if the `type_tag` is a struct, a message or a variant.
    fn is_packet(&self, file: &JvmFile<'_>, type_tag: &TypeTag) -> bool {
        match type_tag {
            TypeTag::Named(name) => file.context().named(name).kind != NamedKind::Enum,
            _ => false,
        }
    }

    /// Checks if the values of the `type_tag` are a list of bytes, which a `ByteList` holds.
    fn is_byte_list(&self, type_tag: &TypeTag) -> bool {
        match type_tag {
            TypeTag::List { base } | TypeTag::Array { base, .. } => {
                matches!(
                    **base,
                    TypeTag::Integer(IntegerType::UnsignedInt8 | IntegerType::SignedInt8)
                )
            }
            _ => false,
        }
    }

    /// Checks if a value of the `type_tag` is the same type in a value and its forms.
    fn is_leaf(&self, file: &JvmFile<'_>, type_tag: &TypeTag) -> bool {
        match type_tag {
            TypeTag::Named(_) => !self.is_packet(file, type_tag),
            TypeTag::List { .. }
            | TypeTag::Array { .. }
            | TypeTag::Set { .. }
            | TypeTag::Map { .. }
            | TypeTag::Option { .. } => self.is_byte_list(type_tag),
            _ => true,
        }
    }

    /// Checks if the `type_tag` holds a struct, a message or a variant, a set or a map.
    ///
    /// # Note
    /// - A builder encodes these with encoders, and any other value with the codec of the value.
    fn needs_encoder(&self, file: &JvmFile<'_>, type_tag: &TypeTag) -> bool {
        match type_tag {
            TypeTag::Named(_) => self.is_packet(file, type_tag),
            TypeTag::List { base } | TypeTag::Array { base, .. } | TypeTag::Option { base } => {
                self.needs_encoder(file, base)
            }
            TypeTag::Set { .. } | TypeTag::Map { .. } => true,
            _ => false,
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

    /// Gets the reference type of a value of the `type_tag`, for a type argument.
    fn ref_type(&self, file: &JvmFile<'_>, type_tag: &TypeTag) -> String {
        if let Some(scalar) = self.scalar_type(file, type_tag) {
            return scalar;
        }
        match type_tag {
            TypeTag::General(GeneralType::Uuid) => file.util("UUID"),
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
            TypeTag::List { base } | TypeTag::Array { base, .. } => match self.primitive_list(base)
            {
                Some(list) => file.rt(list.class),
                None => format!(
                    "{}<{}>",
                    self.collection(file, "List"),
                    self.ref_type(file, base)
                ),
            },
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
            _ => unreachable!("a scalar has its own type"),
        }
    }

    /// Gets the type of the view of a value of the `type_tag` in a ref, for a type argument.
    fn view_ref_type(&self, file: &JvmFile<'_>, type_tag: &TypeTag) -> String {
        if self.is_leaf(file, type_tag) {
            return self.ref_type(file, type_tag);
        }
        match type_tag {
            TypeTag::Named(name) => file.form(name, Form::Ref),
            TypeTag::List { base } | TypeTag::Array { base, .. } => {
                format!(
                    "{}<{}>",
                    self.collection(file, "List"),
                    self.view_ref_type(file, base)
                )
            }
            TypeTag::Set { base } => {
                format!(
                    "{}<{}>",
                    self.collection(file, "Set"),
                    self.view_ref_type(file, base)
                )
            }
            TypeTag::Map { key, value } => format!(
                "{}<{}, {}>",
                self.collection(file, "Map"),
                self.view_ref_type(file, key),
                self.view_ref_type(file, value)
            ),
            TypeTag::Option { base } => {
                format!(
                    "{}<{}>",
                    file.util("Optional"),
                    self.view_ref_type(file, base)
                )
            }
            _ => unreachable!("any other type is a leaf"),
        }
    }
}
