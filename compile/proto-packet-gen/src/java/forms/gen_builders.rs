use crate::java::{Getter, JavaGenerator, Locals, Primitive, StoredField, ValueKind};
use crate::jvm::{CodecConstants, JvmCodecs, JvmField, JvmFile, JvmTypes, NamedKind};
use code_gen::WithStatements;
use code_gen::java::{
    Access, Field, Function, Signature, Var, WithAccess, WithComments, WithResult, WithVarParams,
};
use proto_packet_tree::{GeneralType, IntegerType, TypeTag};

impl JavaGenerator {
    //! Builder Kinds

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
        if let Some(primitive) = Primitive::of(type_tag) {
            return ValueKind::Primitive(primitive);
        }
        match type_tag {
            TypeTag::General(GeneralType::String) => ValueKind::String,
            TypeTag::General(GeneralType::Uuid) => ValueKind::Uuid,
            TypeTag::Integer(IntegerType::UnsignedInt128 | IntegerType::SignedInt128) => {
                ValueKind::Int128
            }
            TypeTag::Named(name) => {
                let java_name: String = file.named(name);
                if file.context().named(name).kind == NamedKind::Enum {
                    ValueKind::Enum(java_name)
                } else {
                    ValueKind::Packet(java_name)
                }
            }
            _ if self.is_constant_encoder(file, type_tag) => {
                ValueKind::Codec(self.codec(file, type_tag))
            }
            _ => {
                let java_type: String = format!(
                    "{}<{}>",
                    file.rt("codec.Encoder"),
                    self.builder_arg(file, type_tag)
                );
                let init: String = self.encoder(file, type_tag);
                ValueKind::Codec(encoders.add(hint, java_type, init))
            }
        }
    }

    /// Gets the statement that writes the stored `primitive` to the `bytes` at the `offset`.
    pub(crate) fn put_primitive(
        &self,
        file: &JvmFile<'_>,
        primitive: Primitive,
        offset: &str,
        stored: &str,
    ) -> String {
        let structs: String = file.rt("codec.Structs");
        let (function, value): (&str, String) = match primitive {
            Primitive::Bool => ("putByte", format!("{stored} ? 1 : 0")),
            Primitive::U8 | Primitive::I8 => ("putByte", stored.to_string()),
            Primitive::U16 | Primitive::I16 => ("putShort", stored.to_string()),
            Primitive::U32 | Primitive::I32 | Primitive::Date => ("putInt", stored.to_string()),
            Primitive::Char => ("putChar", stored.to_string()),
            Primitive::F32 => ("putFloat", stored.to_string()),
            Primitive::F64 => ("putDouble", stored.to_string()),
            _ => ("putLong", stored.to_string()),
        };
        format!("{structs}.{function}(this.bytes, {offset}, {value})")
    }
}

impl JavaGenerator {
    //! Builder Fields

    /// Gets the Java fields of a builder that store the `field`.
    pub(crate) fn gen_builder_stored_fields(
        &self,
        file: &JvmFile<'_>,
        field: &StoredField,
    ) -> Vec<Field> {
        let java_type: String = match field.primitive() {
            Some(primitive) => primitive.stored().to_string(),
            None => self.builder_arg(file, field.field.type_tag),
        };
        let mut fields: Vec<Field> =
            vec![Field::from((field.field.name.as_str(), java_type)).with_access(Access::Private)];
        if field.has_flag() {
            fields.push(
                Field::from((field.field.has().as_str(), "boolean")).with_access(Access::Private),
            );
        }
        fields
    }

    /// Gets the statements that set the `field` of a builder to the `value`, without copying it.
    pub(crate) fn builder_set_statements(
        &self,
        file: &JvmFile<'_>,
        field: &StoredField,
        value: &str,
    ) -> Vec<String> {
        let stored: String = field.stored("this");
        match field.primitive() {
            Some(primitive) => {
                let mut statements: Vec<String> =
                    vec![format!("{stored} = {}", primitive.to_stored(file, value))];
                if field.has_flag() {
                    statements.push(format!("this.{} = true", field.field.has()));
                }
                statements
            }
            None => vec![format!(
                "{stored} = {}.requireNonNull({value})",
                file.util("Objects")
            )],
        }
    }

    /// Generates the setter, the wither, and the clear functions of the `field` of a builder.
    pub(crate) fn gen_builder_field_functions(
        &self,
        file: &JvmFile<'_>,
        field: &StoredField,
    ) -> Vec<Function> {
        let name: &str = field.field.name.as_str();
        let param_type: String = self.builder_param_type(file, field.field.type_tag);
        let mut setter: Function =
            self.gen_setter_signature(field.field.function("set").as_str(), name, &param_type);
        setter.add_comment(format!(" Sets {}.", self.doc_name(field)));
        setter.add_comment("");
        setter.add_comment(format!(" @param {name} the value"));
        for statement in self.builder_set_statements(file, field, name) {
            setter.add_semi(statement);
        }
        let mut wither: Function = Function::from(
            Signature::from(field.field.function("with"))
                .with_result(file.type_name())
                .with_param(Var::from((name, param_type.as_str()))),
        )
        .with_access(Access::Public);
        wither.add_comment(format!(" Sets {}.", self.doc_name(field)));
        wither.add_comment("");
        wither.add_comment(format!(" @param {name} the value"));
        wither.add_comment(" @return this builder");
        let wither: Function = wither
            .with_semi(format!("this.{}({name})", field.field.function("set")))
            .with_semi("return this");
        let mut functions: Vec<Function> = vec![setter, wither];
        if field.field.is_optional {
            functions.push(self.gen_clear(field));
            functions.push(self.gen_without(file, field, "builder"));
        }
        functions
            .into_iter()
            .map(|function: Function| self.deprecate_if(function, field.docs.is_deprecated()))
            .collect()
    }

    /// Generates the `encode` function of a builder, which encodes it to a new byte array.
    pub(crate) fn gen_builder_encode(&self, file: &JvmFile<'_>) -> Function {
        let locals: Locals = Locals::new(file);
        let writer: &str = locals.writer.as_str();
        self.gen_public_function("encode", "byte[]")
            .with_comment(" Encodes the value.")
            .with_comment("")
            .with_comment(" @return the encoded value")
            .with_semi(self.new_writer(file, writer))
            .with_semi(format!("this.encodeTo({writer})"))
            .with_semi(format!("return {writer}.toByteArray()"))
    }
}

impl JavaGenerator {
    //! Getter Docs

    /// Gets the getters of the view interface of the `field`, with their docs and their types.
    ///
    /// # Note
    /// - The bodies of the getters are added by each form.
    pub(crate) fn field_getters(
        &self,
        file: &JvmFile<'_>,
        field: &StoredField,
        is_view: bool,
    ) -> FieldGetters {
        let java_field: &JvmField<'_> = &field.field;
        let type_tag: &TypeTag = java_field.type_tag;
        let primitive: Option<Primitive> = field.primitive();
        let doc_name: String = self.doc_name(field);
        let is_deprecated: bool = field.docs.is_deprecated();
        let (ref_type, view_type): (String, String) = match (java_field.is_optional, primitive) {
            (false, Some(primitive)) => {
                let value_type: String = primitive.value_type(file);
                (value_type.clone(), value_type)
            }
            (false, None) if is_view => (String::default(), self.view_type(file, type_tag)),
            (false, None) => (self.view_ref_type(file, type_tag), String::default()),
            (true, _) if is_view => (
                String::default(),
                format!(
                    "{}<{}>",
                    file.util("Optional"),
                    self.view_arg(file, type_tag)
                ),
            ),
            (true, _) => (
                format!(
                    "{}<{}>",
                    file.util("Optional"),
                    self.view_ref_type(file, type_tag)
                ),
                String::default(),
            ),
        };
        let mut docs: Function = Function::from(Signature::from("x"));
        self.add_comments_or(
            &mut docs,
            field.docs.comments(),
            format!("Gets {doc_name}.").as_str(),
        );
        let mut getter: Getter = Getter::new(java_field.name.as_str(), ref_type, view_type)
            .with_deprecated(is_deprecated);
        getter.comments = docs.comments().to_vec();
        getter.comments.push("".to_string());
        getter.comments.push(if java_field.is_optional {
            " @return the value, if it is present".to_string()
        } else {
            " @return the value".to_string()
        });
        let has: Option<Getter> = java_field.is_optional.then(|| {
            Getter::new(
                java_field.has(),
                "boolean".to_string(),
                "boolean".to_string(),
            )
            .with_deprecated(is_deprecated)
            .with_comment(format!(" Checks if {doc_name} is present."))
            .with_comment("")
            .with_comment(" @return whether it is present")
        });
        let or_default: Option<Getter> = java_field.or_default().map(|name: String| {
            let primitive: Primitive = primitive.expect("an optional number is a primitive");
            let zero: &str = if primitive == Primitive::Bool {
                "false"
            } else {
                "0"
            };
            let stored: String = primitive.stored().to_string();
            Getter::new(name, stored.clone(), stored)
                .with_deprecated(is_deprecated)
                .with_comment(format!(" Gets {doc_name}, or {zero} if it is absent."))
                .with_comment("")
                .with_comment(" @return the value")
        });
        let raw: Option<Getter> = java_field.raw_getter().map(|name: String| {
            let primitive: Primitive = primitive.expect("a time is a primitive");
            let unit: &str = match primitive {
                Primitive::Date => "days since 1970-01-01",
                Primitive::Microtime => "microseconds",
                Primitive::Millitime => "milliseconds",
                Primitive::TimeOfDay => "nanoseconds since midnight",
                _ => "nanoseconds",
            };
            let stored: String = primitive.stored().to_string();
            Getter::new(name, stored.clone(), stored)
                .with_deprecated(is_deprecated)
                .with_comment(format!(
                    " Gets {doc_name} as its number of {unit}, without creating its value."
                ))
                .with_comment("")
                .with_comment(if java_field.is_optional {
                    " @return the number, or 0 if it is absent"
                } else {
                    " @return the number"
                })
        });
        FieldGetters {
            getter,
            has,
            or_default,
            raw,
        }
    }
}

/// The getters of a field in a view interface.
pub(crate) struct FieldGetters {
    /// The getter of the value.
    pub(crate) getter: Getter,

    /// The getter of whether an optional value is present.
    pub(crate) has: Option<Getter>,

    /// The getter of an optional number, or 0.
    pub(crate) or_default: Option<Getter>,

    /// The getter of the stored number of a time.
    pub(crate) raw: Option<Getter>,
}

impl FieldGetters {
    //! Getters

    /// Gets the getters, in the order of the functions of the value.
    pub(crate) fn into_vec(self) -> Vec<Getter> {
        let mut getters: Vec<Getter> = vec![self.getter];
        getters.extend(self.has);
        getters.extend(self.or_default);
        getters.extend(self.raw);
        getters
    }
}
