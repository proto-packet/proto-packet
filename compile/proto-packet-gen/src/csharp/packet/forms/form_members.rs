use crate::csharp::packet::forms::FormNames;
use crate::csharp::{CSharpContext, CSharpGenerator};
use code_gen::WithStatements;
use code_gen::csharp::{
    Access, Class, Constructor, Field, Function, Interface, Modifier, Property, Signature, Struct,
    WithAccess, WithBaseTypes, WithComments, WithConstructors, WithFields, WithFunctions,
    WithModifiers, WithProperties, WithVarParams,
};

impl CSharpGenerator {
    //! Constants

    /// The runtime functions of encoded values.
    pub(crate) const PACKET: &str = "global::ProtoPacket.Packet";

    /// The C# type of the target of encoded bytes.
    const BUFFER_WRITER: &str = "global::System.Buffers.IBufferWriter<byte>";

    /// The C# type of the bytes of a mutable ref.
    const MUTABLE_MEMORY: &str = "global::System.Memory<byte>";

    /// The C# attribute of the value of a `TryGet` function, which is `default` when it fails.
    pub(crate) const MAYBE_NULL: &str =
        "[global::System.Diagnostics.CodeAnalysis.MaybeNullWhen(false)] out";
}

impl CSharpGenerator {
    //! Ref Codec Members

    /// Creates the `Validate` function of a codec, without its body.
    pub(crate) fn codec_validate(&self) -> Function {
        let params: [(&str, &str); 2] = [("source", Self::BYTES), ("levels", "int")];
        self.codec_function(
            "Validate",
            "void",
            &params,
            "Validates all of the <paramref name=\"source\"/>, with the <paramref \
             name=\"levels\"/> left.",
        )
    }

    /// Creates the `ReadRef` function of a codec of the type with the `names`.
    pub(crate) fn codec_read_ref(&self, names: &FormNames) -> Function {
        let params: [(&str, &str); 1] = [("source", CSharpContext::MEMORY)];
        self.codec_function(
            "ReadRef",
            names.ref_path(),
            &params,
            "Reads the ref of the valid <paramref name=\"source\"/>.",
        )
        .with_semi(format!("return new {}(source)", names.ref_path()))
    }
}

impl CSharpGenerator {
    //! Ref Members

    /// Creates the ref of the type with the `names`, with the members of every ref.
    pub(crate) fn ref_struct(&self, names: &FormNames) -> Struct {
        let memory: &str = CSharpContext::MEMORY;
        let type_ident: &str = names.type_ident();
        Struct::from(names.ref_ident())
            .with_comment(format!(
                " A ref of an encoded <see cref=\"{type_ident}\"/>, whose values are read when \
                 they are used."
            ))
            .with_access(Access::Public)
            .with_modifier(Modifier::Readonly)
            .with_base_type(names.view_path())
            .with_field(
                Field::from(("_bytes", memory))
                    .with_access(Access::Private)
                    .with_modifier(Modifier::Readonly),
            )
            .with_constructor(
                Constructor::from(names.ref_ident())
                    .with_comment(" Creates the ref of the valid <paramref name=\"bytes\"/>.")
                    .with_access(Access::Internal)
                    .with_param(("bytes", memory))
                    .with_semi("_bytes = bytes"),
            )
            .with_property(self.bytes_property(memory, "_bytes"))
            .with_function(
                self.form_function(
                    "Create",
                    names.ref_path(),
                    &[("bytes", memory)],
                    "Creates the ref of the <paramref name=\"bytes\"/>, which are validated like \
                     they are decoded.",
                )
                .with_modifier(Modifier::Static)
                .with_semi(format!(
                    "return {}.Ref{}(bytes)",
                    Self::PACKET,
                    names.ref_generics()
                )),
            )
            .with_function(self.decode_function(names, "_bytes.Span"))
            .with_function(
                self.form_function("Encode", "byte[]", &[], "Encodes the value.")
                    .with_semi("return _bytes.ToArray()"),
            )
            .with_function(self.copy_function("_bytes.Span"))
    }

    /// Creates the `Bytes` property of a form, of the C# `bytes_type` with the C# `value`.
    fn bytes_property(&self, bytes_type: &str, value: &str) -> Property {
        Property::from(("Bytes", bytes_type))
            .with_comment(" Gets the encoded bytes.")
            .with_access(Access::Public)
            .with_expression(value)
    }

    /// Creates the `Decode` function of a form of the type with the `names`.
    ///
    /// # Note
    /// - The `bytes` are the C# span of the encoded bytes.
    fn decode_function(&self, names: &FormNames, bytes: &str) -> Function {
        self.form_function("Decode", names.type_path(), &[], "Decodes the value.")
            .with_semi(format!(
                "return {}.Decode<{}, {}>({bytes})",
                Self::PACKET,
                names.type_path(),
                names.codec_path()
            ))
    }

    /// Creates the `Encode` function of a form that copies the encoded `bytes` to a target.
    fn copy_function(&self, bytes: &str) -> Function {
        self.form_function(
            "Encode",
            "void",
            &[("target", Self::BUFFER_WRITER)],
            "Encodes the value to the <paramref name=\"target\"/>.",
        )
        .with_semi(format!("{}.Copy({bytes}, target)", Self::PACKET))
    }

    /// Creates the `AsRef` function of a form of the type with the `names`.
    fn as_ref_function(&self, names: &FormNames) -> Function {
        self.form_function("AsRef", names.ref_path(), &[], "Gets the ref of the bytes.")
            .with_semi(format!("return new {}(_bytes)", names.ref_path()))
    }
}

impl CSharpGenerator {
    //! Buf Members

    /// Creates the buffer of the type with the `names`, with the members of every buffer.
    pub(crate) fn buf_class(&self, names: &FormNames, is_struct: bool) -> Class {
        let type_ident: &str = names.type_ident();
        let buf_ident: &str = names.buf_ident();
        let mut class: Class = Class::from(buf_ident)
            .with_comment(format!(
                " A buffer of an encoded <see cref=\"{type_ident}\"/>, whose values are set in its \
                 bytes."
            ))
            .with_access(Access::Public)
            .with_modifier(Modifier::Sealed)
            .with_base_type(names.view_path())
            .with_field(Field::from(("_bytes", "byte[]")).with_access(Access::Private))
            .with_constructor(
                Constructor::from(buf_ident)
                    .with_comment(" Creates the buffer of the valid <paramref name=\"bytes\"/>.")
                    .with_access(Access::Private)
                    .with_param(("bytes", "byte[]"))
                    .with_semi("_bytes = bytes"),
            )
            .with_property(self.bytes_property(CSharpContext::MEMORY, "_bytes"))
            .with_function(
                self.form_function(
                    "Create",
                    buf_ident,
                    &[("bytes", Self::BYTES)],
                    "Creates a buffer of a copy of the <paramref name=\"bytes\"/>, which are \
                     validated like they are decoded.",
                )
                .with_modifier(Modifier::Static)
                .with_semi(format!(
                    "{}.Validate{}(bytes)",
                    Self::PACKET,
                    names.ref_generics()
                ))
                .with_semi(format!("return new {buf_ident}(bytes.ToArray())")),
            )
            .with_function(
                self.form_function(
                    "From",
                    buf_ident,
                    &[("value", names.type_path())],
                    "Creates a buffer of the encoded <paramref name=\"value\"/>.",
                )
                .with_modifier(Modifier::Static)
                .with_semi(format!(
                    "return new {buf_ident}({}.Encode<{}, {}>(value))",
                    Self::PACKET,
                    names.type_path(),
                    names.codec_path()
                )),
            )
            .with_function(
                self.form_function(
                    "From",
                    buf_ident,
                    &[("value", names.ref_path())],
                    "Creates a buffer of a copy of the bytes of the <paramref name=\"value\"/>.",
                )
                .with_modifier(Modifier::Static)
                .with_semi(format!("return new {buf_ident}(value.Bytes.ToArray())")),
            )
            .with_function(self.as_ref_function(names));
        if is_struct {
            class.add_function(
                self.form_function(
                    "AsMut",
                    names.mut_path(),
                    &[],
                    "Gets the mutable ref of the bytes, until a field of a variable size is set.",
                )
                .with_semi(format!("return new {}(_bytes)", names.mut_path())),
            );
        }
        class.add_function(self.decode_function(names, "_bytes"));
        class.add_function(
            self.form_function("Encode", "byte[]", &[], "Encodes the value.")
                .with_semi("return (byte[])_bytes.Clone()"),
        );
        class.add_function(self.copy_function("_bytes"));
        class
    }
}

impl CSharpGenerator {
    //! Mut Members

    /// Creates the mutable ref of the struct with the `names`, with the members of every mutable
    /// ref.
    pub(crate) fn mut_struct(&self, names: &FormNames) -> Struct {
        let memory: &str = Self::MUTABLE_MEMORY;
        let type_ident: &str = names.type_ident();
        Struct::from(names.mut_ident())
            .with_comment(format!(
                " A mutable ref of an encoded <see cref=\"{type_ident}\"/>, whose fields of a fixed \
                 size are set in its bytes."
            ))
            .with_access(Access::Public)
            .with_modifier(Modifier::Readonly)
            .with_field(
                Field::from(("_bytes", memory))
                    .with_access(Access::Private)
                    .with_modifier(Modifier::Readonly),
            )
            .with_constructor(
                Constructor::from(names.mut_ident())
                    .with_comment(
                        " Creates the mutable ref of the valid <paramref name=\"bytes\"/>.",
                    )
                    .with_access(Access::Internal)
                    .with_param(("bytes", memory))
                    .with_semi("_bytes = bytes"),
            )
            .with_property(self.bytes_property(memory, "_bytes"))
            .with_function(
                self.form_function(
                    "Create",
                    names.mut_path(),
                    &[("bytes", memory)],
                    "Creates the mutable ref of the <paramref name=\"bytes\"/>, which are \
                     validated like they are decoded.",
                )
                .with_modifier(Modifier::Static)
                .with_semi(format!(
                    "{}.Validate{}(bytes.Span)",
                    Self::PACKET,
                    names.ref_generics()
                ))
                .with_semi(format!("return new {}(bytes)", names.mut_path())),
            )
            .with_function(self.as_ref_function(names))
    }
}

impl CSharpGenerator {
    //! Builder Members

    /// Gets the C# interface of the encoder of the builder with the `names`.
    pub(crate) fn encoder_interface(&self, names: &FormNames) -> String {
        format!(
            "{}.IEncoder<{}>",
            CSharpContext::CODECS,
            names.builder_path()
        )
    }

    /// Adds the members of every builder of the type with the `names` to the `builder`.
    ///
    /// # Note
    /// - The `size` is the size of every encoded value, or `None` when it is variable-size.
    pub(crate) fn add_builder_members<B>(
        &self,
        builder: &mut B,
        names: &FormNames,
        size: Option<usize>,
    ) where
        B: WithProperties + WithFunctions,
    {
        let size: String = match size {
            Some(size) => size.to_string(),
            None => format!("{}.Codec.VariableSize", CSharpContext::CODECS),
        };
        builder.add_property(
            Property::from((format!("{}.Size", self.encoder_interface(names)), "int"))
                .with_modifier(Modifier::Static)
                .with_expression(size),
        );
        let generics: String = format!("<{}, {}>", names.builder_path(), names.builder_path());
        builder.add_function(
            self.form_function("Encode", "byte[]", &[], "Encodes the value.")
                .with_semi(format!("return {}.Encode{generics}(this)", Self::PACKET)),
        );
        builder.add_function(
            self.form_function(
                "Encode",
                "void",
                &[("target", Self::BUFFER_WRITER)],
                "Encodes the value to the <paramref name=\"target\"/>.",
            )
            .with_semi(format!("{}.Encode{generics}(this, target)", Self::PACKET)),
        );
    }

    /// Creates the `From` function of the builder with the `names`, without its body.
    pub(crate) fn builder_from(&self, names: &FormNames) -> Function {
        self.form_function(
            "From",
            names.builder_path(),
            &[("value", names.type_path())],
            "Creates the builder of the native <paramref name=\"value\"/>.",
        )
        .with_modifier(Modifier::Static)
    }

    /// Creates the explicit `Write` function of the encoder of the builder with the `names`,
    /// without its body.
    pub(crate) fn encoder_write(&self, names: &FormNames) -> Function {
        let signature: Signature =
            Signature::from(format!("{}.Write", self.encoder_interface(names)))
                .with_param(("writer", Self::PACKET_WRITER))
                .with_param(("value", names.builder_path()))
                .with_param(("levels", "int"));
        Function::from(signature).with_modifier(Modifier::Static)
    }
}

impl CSharpGenerator {
    //! View Members

    /// Creates the view of the type with the `names`, without its members.
    pub(crate) fn view_interface(&self, names: &FormNames) -> Interface {
        let type_ident: &str = names.type_ident();
        Interface::from(names.view_ident())
            .with_comment(format!(
                " The read access to a <see cref=\"{type_ident}\"/>, which its native value, its \
                 ref and its buffer have."
            ))
            .with_access(Access::Public)
    }
}

impl CSharpGenerator {
    //! Functions

    /// Creates the public function of a form with the `name`, the `result` and the `params`.
    pub(crate) fn form_function(
        &self,
        name: &str,
        result: &str,
        params: &[(&str, &str)],
        doc: &str,
    ) -> Function {
        let mut signature: Signature = Signature::from(name).with_result(result);
        for (param, param_type) in params {
            signature.add_param((*param, *param_type));
        }
        Function::from(signature)
            .with_comment(format!(" {doc}"))
            .with_access(Access::Public)
    }
}
