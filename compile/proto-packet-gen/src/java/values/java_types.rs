use crate::java::{JavaGenerator, Primitive};
use crate::jvm::{JvmCodecs, JvmFile, JvmTypes, PrimitiveList};
use proto_packet_tree::{GeneralType, TypeTag};

impl JvmTypes for JavaGenerator {
    const COLLECTIONS: &'static str = "java.util";

    fn scalar_type(&self, file: &JvmFile<'_>, type_tag: &TypeTag) -> Option<String> {
        match type_tag {
            TypeTag::General(GeneralType::String) => Some("String".to_string()),
            _ => Primitive::of(type_tag).map(|primitive: Primitive| primitive.boxed(file)),
        }
    }
}

impl JvmCodecs for JavaGenerator {
    const LAYOUT: &'static str = "codec.Codec";

    fn scalar_view(
        &self,
        file: &JvmFile<'_>,
        type_tag: &TypeTag,
        bytes: &str,
        offset: &str,
    ) -> Option<String> {
        let primitive: Primitive = Primitive::of(type_tag)?;
        let stored: String = self.view_read(file, primitive, bytes, offset);
        Some(primitive.to_value(file, stored.as_str()))
    }
}

impl JavaGenerator {
    //! Java Types

    /// Gets the Java type of a value of the `type_tag`.
    ///
    /// # Note
    /// - A value stored as a primitive is that primitive, or the runtime type of a time.
    pub(crate) fn value_type(&self, file: &JvmFile<'_>, type_tag: &TypeTag) -> String {
        match Primitive::of(type_tag) {
            Some(primitive) => primitive.value_type(file),
            None => self.ref_type(file, type_tag),
        }
    }

    /// Gets the Java type of a parameter a value of the `type_tag` is given by.
    ///
    /// # Note
    /// - A set or a map is any set or map, which the setter copies in the order of its type.
    pub(crate) fn param_type(&self, file: &JvmFile<'_>, type_tag: &TypeTag) -> String {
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
}

impl JavaGenerator {
    //! Setters

    /// Gets the expression of the stored value of the non-null `value` a setter is given.
    ///
    /// # Note
    /// - A list, a set or a map is copied to an immutable one, in the order of its type.
    /// - The length of an array is checked.
    /// - A decimal is checked and given the scale of its type, including in collections.
    pub(crate) fn stored_ref(&self, file: &JvmFile<'_>, type_tag: &TypeTag, value: &str) -> String {
        let containers: String = file.rt("codec.Containers");
        let codec = |type_tag: &TypeTag| self.codec(file, type_tag);
        match type_tag {
            TypeTag::List { base } if PrimitiveList::of(base).is_none() => {
                match self.fixed_checker(file, base, &codec) {
                    Some(check) => format!("{containers}.copyList({value}, {check})"),
                    None => format!("{containers}.copyList({value})"),
                }
            }
            TypeTag::Array { len, base } => match PrimitiveList::of(base) {
                Some(_) => format!("{containers}.checkArray({value}, {len})"),
                None => match self.fixed_checker(file, base, &codec) {
                    Some(check) => format!("{containers}.copyArray({value}, {len}, {check})"),
                    None => format!("{containers}.copyArray({value}, {len})"),
                },
            },
            TypeTag::Set { base } => match self.fixed_checker(file, base, &codec) {
                Some(check) => format!(
                    "{containers}.copySet({value}, {}, {check})",
                    self.codec(file, base)
                ),
                None => format!("{containers}.copySet({value}, {})", self.codec(file, base)),
            },
            TypeTag::Map { key, value: val } => {
                let check_key: Option<String> = self.fixed_checker(file, key, &codec);
                let check_value: Option<String> = self.fixed_checker(file, val, &codec);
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
            TypeTag::Option { base } => match self.fixed_checker(file, base, &codec) {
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
        file: &JvmFile<'_>,
        type_tag: &TypeTag,
        value: &str,
    ) -> String {
        if self.contains_fixed(type_tag) {
            self.stored_ref(file, type_tag, value)
        } else {
            value.to_string()
        }
    }
}
