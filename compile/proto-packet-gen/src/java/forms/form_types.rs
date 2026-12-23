use crate::java::{JavaGenerator, Primitive};
use crate::jvm::{Form, JvmCodecs, JvmFile, JvmTypes};
use proto_packet_tree::TypeTag;

impl JavaGenerator {
    //! Ref Types

    /// Gets the expression of the stored value of the `primitive` in the checked `bytes`.
    pub(crate) fn view_read(
        &self,
        file: &JvmFile<'_>,
        primitive: Primitive,
        bytes: &str,
        offset: &str,
    ) -> String {
        let views: String = file.rt("codec.Views");
        let read: String = file.rt("codec.Read");
        match primitive {
            Primitive::Bool => format!("{views}.bool({bytes}, {offset})"),
            Primitive::F32 => format!("{views}.f32({bytes}, {offset})"),
            Primitive::F64 => format!("{views}.f64({bytes}, {offset})"),
            Primitive::Char => format!("{read}.u32({bytes}, {offset})"),
            Primitive::TimeOfDay => format!("{read}.u64({bytes}, {offset})"),
            _ => primitive.read(file, bytes, offset),
        }
    }
}

impl JavaGenerator {
    //! View Types

    /// Gets the Java type of a value of the `type_tag` in a view interface.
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
                format!("{}<{}>", file.util("List"), self.view_arg(file, base))
            }
            TypeTag::Set { base } => {
                format!("{}<{}>", file.util("Set"), self.view_arg(file, base))
            }
            TypeTag::Map { key, value } => format!(
                "{}<{}, {}>",
                file.util("Map"),
                self.view_arg(file, key),
                self.view_arg(file, value)
            ),
            TypeTag::Option { base } => {
                format!("{}<{}>", file.util("Optional"), self.view_arg(file, base))
            }
            _ => unreachable!("any other type is a leaf"),
        }
    }

    /// Gets the type argument of a value of the `type_tag` in a view interface.
    pub(crate) fn view_arg(&self, file: &JvmFile<'_>, type_tag: &TypeTag) -> String {
        if self.is_leaf(file, type_tag) {
            self.ref_type(file, type_tag)
        } else {
            format!("? extends {}", self.view_type(file, type_tag))
        }
    }
}

impl JavaGenerator {
    //! Builder Types

    /// Gets the Java type of a parameter a builder or a buf takes a value of the `type_tag` by.
    ///
    /// # Note
    /// - A struct, a message or a variant is any of its forms.
    /// - A set and the keys of a map are in any order.
    pub(crate) fn builder_param_type(&self, file: &JvmFile<'_>, type_tag: &TypeTag) -> String {
        match Primitive::of(type_tag) {
            Some(primitive) => primitive.value_type(file),
            None => self.builder_arg(file, type_tag),
        }
    }

    /// Gets the type argument of a value of the `type_tag` a builder or a buf takes.
    pub(crate) fn builder_arg(&self, file: &JvmFile<'_>, type_tag: &TypeTag) -> String {
        if !self.needs_encoder(file, type_tag) {
            return self.ref_type(file, type_tag);
        }
        let wild =
            |base: &TypeTag| -> String { format!("? extends {}", self.builder_arg(file, base)) };
        match type_tag {
            TypeTag::Named(name) => format!("{}<{}>", file.rt("Source"), file.named(name)),
            TypeTag::List { base } | TypeTag::Array { base, .. } => {
                format!("{}<{}>", file.util("List"), wild(base))
            }
            TypeTag::Set { base } => format!(
                "{}<? extends {}>",
                file.util("Collection"),
                self.ref_type(file, base)
            ),
            TypeTag::Map { key, value } => format!(
                "{}<? extends {}, {}>",
                file.util("Map"),
                self.ref_type(file, key),
                wild(value)
            ),
            TypeTag::Option { base } => format!("{}<{}>", file.util("Optional"), wild(base)),
            _ => unreachable!("a type without an encoder has a codec"),
        }
    }

    /// Checks if the encoder of the `type_tag` is a constant of a named type or of the runtime.
    pub(crate) fn is_constant_encoder(&self, file: &JvmFile<'_>, type_tag: &TypeTag) -> bool {
        !self.needs_encoder(file, type_tag) && self.is_constant_codec(type_tag)
    }
}
