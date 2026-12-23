use crate::jvm::{Form, NamedKind};
use crate::kotlin::{
    CodecConstants, KotlinFile, KotlinGenerator, KotlinTime, Primitive, ValueKind,
};
use proto_packet_tree::{FloatType, GeneralType, IntegerType, TypeTag};

impl KotlinGenerator {
    //! Kinds

    /// Checks if the `type_tag` is a struct, a message or a variant.
    pub(crate) fn is_packet(&self, file: &KotlinFile, type_tag: &TypeTag) -> bool {
        match type_tag {
            TypeTag::Named(name) => file.context().named(name).kind != NamedKind::Enum,
            _ => false,
        }
    }

    /// Checks if the values of the `type_tag` are a list of bytes, which a `ByteList` holds.
    fn is_byte_list(&self, type_tag: &TypeTag) -> bool {
        match type_tag {
            TypeTag::List { base } | TypeTag::Array { base, .. } => {
                matches!(Primitive::of(base), Some(Primitive::U8 | Primitive::I8))
            }
            _ => false,
        }
    }

    /// Checks if a value of the `type_tag` is the same Kotlin type in a value and its forms.
    fn is_leaf(&self, file: &KotlinFile, type_tag: &TypeTag) -> bool {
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
    fn needs_encoder(&self, file: &KotlinFile, type_tag: &TypeTag) -> bool {
        match type_tag {
            TypeTag::Named(_) => self.is_packet(file, type_tag),
            TypeTag::List { base } | TypeTag::Array { base, .. } | TypeTag::Option { base } => {
                self.needs_encoder(file, base)
            }
            TypeTag::Set { .. } | TypeTag::Map { .. } => true,
            _ => false,
        }
    }

    /// Gets the names of the Kotlin collection with the `name`. (ex: `Set`)
    fn kt_collection(&self, file: &KotlinFile, name: &str) -> String {
        file.name(format!("kotlin.collections.{name}").as_str())
    }
}

impl KotlinGenerator {
    //! Ref Types

    /// Gets the Kotlin type of the view of a value of the `type_tag` in a ref.
    pub(crate) fn view_ref_type(&self, file: &KotlinFile, type_tag: &TypeTag) -> String {
        if self.is_leaf(file, type_tag) {
            return self.ref_type(file, type_tag);
        }
        match type_tag {
            TypeTag::Named(name) => file.form(name, Form::Ref),
            TypeTag::List { base } | TypeTag::Array { base, .. } => {
                format!("{}<{}>", self.kt_list(file), self.view_ref_type(file, base))
            }
            TypeTag::Set { base } => format!(
                "{}<{}>",
                self.kt_collection(file, "Set"),
                self.view_ref_type(file, base)
            ),
            TypeTag::Map { key, value } => format!(
                "{}<{}, {}>",
                self.kt_collection(file, "Map"),
                self.view_ref_type(file, key),
                self.view_ref_type(file, value)
            ),
            TypeTag::Option { base } => format!(
                "{}<{}>",
                file.util("Optional"),
                self.view_ref_type(file, base)
            ),
            _ => unreachable!("any other type is a leaf"),
        }
    }

    /// Gets the expression of the viewer of the values of the `type_tag` in a ref.
    pub(crate) fn viewer(&self, file: &KotlinFile, type_tag: &TypeTag) -> String {
        let views: String = file.rt("codec.Views");
        if self.is_byte_list(type_tag) {
            return format!("{views}.BYTES");
        }
        match type_tag {
            TypeTag::General(GeneralType::String) => format!("{views}.STRING"),
            TypeTag::Named(name) if self.is_packet(file, type_tag) => {
                format!("{}.VIEWER", file.form(name, Form::Ref))
            }
            TypeTag::List { base } => format!(
                "{views}.list({}, {})",
                self.codec(file, base),
                self.viewer(file, base)
            ),
            TypeTag::Array { len, base } => format!(
                "{views}.array({}, {}, {len})",
                self.codec(file, base),
                self.viewer(file, base)
            ),
            TypeTag::Set { base } => format!(
                "{views}.set({}, {})",
                self.codec(file, base),
                self.viewer(file, base)
            ),
            TypeTag::Map { key, value } => format!(
                "{views}.map({}, {}, {}, {})",
                self.codec(file, key),
                self.viewer(file, key),
                self.codec(file, value),
                self.viewer(file, value)
            ),
            TypeTag::Option { base } => format!(
                "{views}.option({}, {})",
                self.codec(file, base),
                self.viewer(file, base)
            ),
            _ => format!("{views}.decoded({})", self.codec(file, type_tag)),
        }
    }

    /// Gets the expression of the view of the value of the `type_tag` in the checked `bytes`.
    ///
    /// # Note
    /// - A viewer that isn't a constant is added to the `viewers`, named after the `hint`.
    pub(crate) fn ref_value(
        &self,
        file: &KotlinFile,
        viewers: &CodecConstants,
        hint: &str,
        type_tag: &TypeTag,
        range: [&str; 3],
    ) -> String {
        let [bytes, start, end]: [&str; 3] = range;
        if let Some(primitive) = Primitive::of(type_tag) {
            return primitive.read(file, bytes, start);
        }
        if let Some(time) = KotlinTime::of(type_tag) {
            return time.read(file, bytes, start);
        }
        if self.is_byte_list(type_tag) {
            return format!(
                "{}.wrap({bytes}, {start}, {end})",
                file.rt("types.ByteList")
            );
        }
        let read: String = file.rt("codec.Read");
        match type_tag {
            TypeTag::General(GeneralType::String) => {
                format!("{}.string({bytes}, {start}, {end})", file.rt("codec.Views"))
            }
            TypeTag::General(GeneralType::Uuid) => format!("{read}.uuid({bytes}, {start})"),
            TypeTag::Integer(IntegerType::UnsignedInt128 | IntegerType::SignedInt128) => {
                format!("{read}.u128({bytes}, {start})")
            }
            TypeTag::Named(name) if !self.is_packet(file, type_tag) => format!(
                "{}.fromTagNumber({}.enumTag({bytes}, {start}))",
                file.named(name),
                file.rt("codec.Views")
            ),
            TypeTag::Named(name) => format!(
                "{}.VIEWER.view({bytes}, {start}, {end})",
                file.form(name, Form::Ref)
            ),
            TypeTag::General(GeneralType::Bitset | GeneralType::BigInt)
            | TypeTag::Float(FloatType::Float16 | FloatType::Float128)
            | TypeTag::Fixed(_)
            | TypeTag::Probability(_) => format!(
                "{}.decode({}, {bytes}, {start}, {end})",
                file.rt("codec.Views"),
                self.codec(file, type_tag)
            ),
            _ => {
                let kotlin_type: String = format!(
                    "{}<{}>",
                    file.rt("codec.Viewer"),
                    self.view_ref_type(file, type_tag)
                );
                let viewer: String = viewers.add(hint, kotlin_type, self.viewer(file, type_tag));
                format!("{viewer}.view({bytes}, {start}, {end})")
            }
        }
    }
}

impl KotlinGenerator {
    //! View Types

    /// Gets the Kotlin type of a value of the `type_tag` in a view interface.
    ///
    /// # Note
    /// - A struct, a message or a variant is its view.
    /// - A collection of them holds any of their forms.
    pub(crate) fn view_type(&self, file: &KotlinFile, type_tag: &TypeTag) -> String {
        if self.is_leaf(file, type_tag) {
            return self.ref_type(file, type_tag);
        }
        match type_tag {
            TypeTag::Named(name) => file.form(name, Form::View),
            TypeTag::List { base } | TypeTag::Array { base, .. } => {
                format!("{}<{}>", self.kt_list(file), self.view_type(file, base))
            }
            TypeTag::Set { base } => format!(
                "{}<{}>",
                self.kt_collection(file, "Set"),
                self.view_type(file, base)
            ),
            TypeTag::Map { key, value } => format!(
                "{}<{}, {}>",
                self.kt_collection(file, "Map"),
                self.view_arg(file, key),
                self.view_type(file, value)
            ),
            TypeTag::Option { base } => {
                format!("{}<{}>", file.util("Optional"), self.view_arg(file, base))
            }
            _ => unreachable!("any other type is a leaf"),
        }
    }

    /// Gets the type argument of a value of the `type_tag` in a type that isn't covariant.
    fn view_arg(&self, file: &KotlinFile, type_tag: &TypeTag) -> String {
        if self.is_leaf(file, type_tag) {
            self.ref_type(file, type_tag)
        } else {
            format!("out {}", self.view_type(file, type_tag))
        }
    }
}

impl KotlinGenerator {
    //! Builder Types

    /// Gets the Kotlin type of a value of the `type_tag` a builder or a buf takes.
    ///
    /// # Note
    /// - A struct, a message or a variant is any of its forms.
    /// - A set and the keys of a map are in any order.
    pub(crate) fn builder_type(&self, file: &KotlinFile, type_tag: &TypeTag) -> String {
        if !self.needs_encoder(file, type_tag) {
            return self.ref_type(file, type_tag);
        }
        match type_tag {
            TypeTag::Named(name) => format!("{}<{}>", file.rt("Source"), file.named(name)),
            TypeTag::List { base } | TypeTag::Array { base, .. } => {
                format!("{}<{}>", self.kt_list(file), self.builder_type(file, base))
            }
            TypeTag::Set { base } => format!(
                "{}<{}>",
                self.kt_collection(file, "Collection"),
                self.ref_type(file, base)
            ),
            TypeTag::Map { key, value } => format!(
                "{}<out {}, {}>",
                self.kt_collection(file, "Map"),
                self.ref_type(file, key),
                self.builder_type(file, value)
            ),
            TypeTag::Option { base } => format!(
                "{}<out {}>",
                file.util("Optional"),
                self.builder_type(file, base)
            ),
            _ => unreachable!("a type without an encoder has a codec"),
        }
    }

    /// Gets the expression of the encoder of the values of the `type_tag` a builder takes.
    fn encoder(&self, file: &KotlinFile, type_tag: &TypeTag) -> String {
        if !self.needs_encoder(file, type_tag) {
            return self.codec(file, type_tag);
        }
        let encoders: String = file.rt("codec.Encoders");
        match type_tag {
            TypeTag::Named(_) => format!("{encoders}.source({})", self.codec(file, type_tag)),
            TypeTag::List { base } => format!("{encoders}.list({})", self.encoder(file, base)),
            TypeTag::Array { len, base } => {
                format!("{encoders}.array({}, {len})", self.encoder(file, base))
            }
            TypeTag::Set { base } => format!("{encoders}.set({})", self.codec(file, base)),
            TypeTag::Map { key, value } => format!(
                "{encoders}.map({}, {})",
                self.codec(file, key),
                self.encoder(file, value)
            ),
            TypeTag::Option { base } => {
                format!("{encoders}.option({})", self.encoder(file, base))
            }
            _ => unreachable!("a type without an encoder has a codec"),
        }
    }

    /// Gets the kind of a value of the `type_tag` a builder or a buf takes.
    ///
    /// # Note
    /// - An encoder that isn't a constant is added to the `encoders`, named after the `hint`.
    pub(crate) fn builder_kind(
        &self,
        file: &KotlinFile,
        encoders: &CodecConstants,
        hint: &str,
        type_tag: &TypeTag,
    ) -> ValueKind {
        if matches!(type_tag, TypeTag::Named(_)) || !self.needs_encoder(file, type_tag) {
            return self.value_kind(file, encoders, hint, type_tag);
        }
        let kotlin_type: String = format!(
            "{}<{}>",
            file.rt("codec.Encoder"),
            self.builder_type(file, type_tag)
        );
        ValueKind::Codec(encoders.add(hint, kotlin_type, self.encoder(file, type_tag)))
    }
}
