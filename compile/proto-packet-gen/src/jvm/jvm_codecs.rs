use crate::jvm::{CodecConstants, Form, JvmFile, JvmNames, JvmTypes, scalar_codec};
use proto_packet_tree::{
    FloatType, GeneralType, IntegerType, ModPath, QualifiedName, TypeDec, TypeTag, WithTypeName,
};

/// The expressions of the runtime codecs, viewers and encoders a JVM generator uses.
pub(crate) trait JvmCodecs: JvmNames + JvmTypes {
    /// The runtime type whose constants a layout check names. (ex: `codec.Codec`)
    const LAYOUT: &'static str;

    /// Gets the expression of the view of a value stored as a primitive or of a time.
    ///
    /// # Note
    /// - The value is at the `offset` of the checked `bytes`.
    fn scalar_view(
        &self,
        file: &JvmFile<'_>,
        type_tag: &TypeTag,
        bytes: &str,
        offset: &str,
    ) -> Option<String>;

    /// Gets the path of the runtime type that has the codec of a scalar of the `type_tag`.
    fn scalar_codecs(&self, _type_tag: &TypeTag) -> &'static str {
        "codec.Scalars"
    }

    /// Gets the expression of the codec of the values of the `type_tag`.
    fn codec(&self, file: &JvmFile<'_>, type_tag: &TypeTag) -> String {
        if let Some(scalar) = scalar_codec(type_tag) {
            return format!("{}.{scalar}", file.rt(self.scalar_codecs(type_tag)));
        }
        match type_tag {
            TypeTag::Named(name) => format!("{}.{}", file.named(name), Self::CODEC_FIELD),
            TypeTag::List { base } => match self.primitive_list(base) {
                Some(list) => format!("{}.{}", file.rt(list.codecs), list.list_codec),
                None => format!(
                    "{}.list({})",
                    file.rt("codec.Containers"),
                    self.codec(file, base)
                ),
            },
            TypeTag::Array { len, base } => match self.primitive_list(base) {
                Some(list) => format!("{}.{}({len})", file.rt(list.codecs), list.array_codec),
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
            _ => unreachable!("a scalar has a codec in `Scalars`"),
        }
    }

    /// Checks if the codec of the `type_tag` is a constant of a named type or of the runtime.
    ///
    /// # Note
    /// - Any other codec is created once, in a constant of the generated type.
    fn is_constant_codec(&self, type_tag: &TypeTag) -> bool {
        match type_tag {
            TypeTag::List { base } => self.primitive_list(base).is_some(),
            TypeTag::Array { .. } | TypeTag::Set { .. } | TypeTag::Map { .. } => false,
            TypeTag::Option { .. } => false,
            _ => true,
        }
    }

    /// Gets the expression of the codec of a value of the `type_tag`.
    ///
    /// # Note
    /// - A codec that isn't a constant is added to the `constants`, named after the `hint`.
    fn value_codec(
        &self,
        file: &JvmFile<'_>,
        constants: &CodecConstants,
        hint: &str,
        type_tag: &TypeTag,
    ) -> String {
        if self.is_constant_codec(type_tag) {
            return self.codec(file, type_tag);
        }
        let type_name: String = format!(
            "{}<{}>",
            file.rt("codec.Codec"),
            self.ref_type(file, type_tag)
        );
        constants.add(hint, type_name, self.codec(file, type_tag))
    }

    /// Gets the expression of the viewer of the values of the `type_tag` in a ref.
    fn viewer(&self, file: &JvmFile<'_>, type_tag: &TypeTag) -> String {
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
    fn ref_value(
        &self,
        file: &JvmFile<'_>,
        viewers: &CodecConstants,
        hint: &str,
        type_tag: &TypeTag,
        range: [&str; 3],
    ) -> String {
        let [bytes, start, end]: [&str; 3] = range;
        if let Some(scalar) = self.scalar_view(file, type_tag, bytes, start) {
            return scalar;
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
                let type_name: String = format!(
                    "{}<{}>",
                    file.rt("codec.Viewer"),
                    self.view_ref_type(file, type_tag)
                );
                let viewer: String = viewers.add(hint, type_name, self.viewer(file, type_tag));
                format!("{viewer}.view({bytes}, {start}, {end})")
            }
        }
    }

    /// Gets the expression of the encoder of the values of the `type_tag` a builder takes.
    fn encoder(&self, file: &JvmFile<'_>, type_tag: &TypeTag) -> String {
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

    /// Gets the `UnaryOperator` expression that checks decimals in values of the `type_tag`.
    fn fixed_checker<C>(&self, file: &JvmFile<'_>, type_tag: &TypeTag, codec: &C) -> Option<String>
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

    /// Generates the check of each type of a dependency that the layout of the `type_dec` depends on.
    ///
    /// # Note
    /// - Only a struct has a layout, so any other type has no checks.
    /// - A buf or a mut checks its bytes with the ref of the struct, so it has no checks of its own.
    fn gen_layout_checks(
        &self,
        file: &JvmFile<'_>,
        mod_path: &ModPath,
        type_dec: &TypeDec,
    ) -> Vec<String> {
        let name: QualifiedName =
            QualifiedName::from_parts(mod_path.to_ref(), type_dec.type_name());
        file.context()
            .struct_dependencies()
            .types(&name)
            .map(|name: &QualifiedName| self.gen_layout_check(file, name))
            .collect()
    }

    /// Generates the statement that checks the type of a dependency with the `name`.
    fn gen_layout_check(&self, file: &JvmFile<'_>, name: &QualifiedName) -> String {
        let type_tag: TypeTag = TypeTag::Named(name.clone());
        let layout: String = file.rt(Self::LAYOUT);
        let size: String = match file.context().layout().fixed_size(name.to_ref()) {
            Some(size) => size.to_string(),
            None => format!("{layout}.VARIABLE"),
        };
        let absence: &str = if file.context().layout().is_enum(&type_tag) {
            "ZERO_TAG"
        } else if file.context().layout().is_variant(&type_tag) {
            "EMPTY"
        } else {
            "PRESENCE_BYTE"
        };
        format!(
            "{}.check({}, {}, {size}, {layout}.Absence.{absence})",
            file.rt("codec.Dependencies"),
            self.string_literal(name.value()),
            self.codec(file, &type_tag),
        )
    }
}
