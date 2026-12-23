use crate::jvm::{CodecConstants, Form, JvmCodecs, JvmFile, JvmTypes};
use crate::kotlin::{KotlinGenerator, ValueKind};
use proto_packet_tree::TypeTag;

impl KotlinGenerator {
    //! View Types

    /// Gets the Kotlin type of a value of the `type_tag` in a view interface.
    ///
    /// # Note
    /// - A struct, a message or a variant is its view.
    /// - A collection of them holds any of their forms.
    pub(crate) fn view_type(&self, file: &JvmFile<'_>, type_tag: &TypeTag) -> String {
        if self.is_leaf(file, type_tag) {
            return self.ref_type(file, type_tag);
        }
        match type_tag {
            TypeTag::Named(name) => file.form(name, Form::View),
            TypeTag::List { base } | TypeTag::Array { base, .. } => {
                format!(
                    "{}<{}>",
                    self.collection(file, "List"),
                    self.view_type(file, base)
                )
            }
            TypeTag::Set { base } => format!(
                "{}<{}>",
                self.collection(file, "Set"),
                self.view_type(file, base)
            ),
            TypeTag::Map { key, value } => format!(
                "{}<{}, {}>",
                self.collection(file, "Map"),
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
    fn view_arg(&self, file: &JvmFile<'_>, type_tag: &TypeTag) -> String {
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
    pub(crate) fn builder_type(&self, file: &JvmFile<'_>, type_tag: &TypeTag) -> String {
        if !self.needs_encoder(file, type_tag) {
            return self.ref_type(file, type_tag);
        }
        match type_tag {
            TypeTag::Named(name) => format!("{}<{}>", file.rt("Source"), file.named(name)),
            TypeTag::List { base } | TypeTag::Array { base, .. } => {
                format!(
                    "{}<{}>",
                    self.collection(file, "List"),
                    self.builder_type(file, base)
                )
            }
            TypeTag::Set { base } => format!(
                "{}<{}>",
                self.collection(file, "Collection"),
                self.ref_type(file, base)
            ),
            TypeTag::Map { key, value } => format!(
                "{}<out {}, {}>",
                self.collection(file, "Map"),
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

    /// Gets the kind of a value of the `type_tag` a builder or a buf takes.
    ///
    /// # Note
    /// - An encoder that isn't a constant is added to the `encoders`, named after the `hint`.
    pub(crate) fn builder_kind(
        &self,
        file: &JvmFile<'_>,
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
