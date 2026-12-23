use crate::csharp::{CSharpContext, CSharpGenerator, ValueForm};
use code_gen::csharp::{
    Access, Function, Modifier, Property, Signature, Struct, WithAccess, WithBaseTypes,
    WithComments, WithModifiers, WithVarParams,
};

impl CSharpGenerator {
    //! Constants

    /// The statement that takes the level of a struct, a message or a variant.
    pub(crate) const BELOW: &str = "levels = global::ProtoPacket.Codecs.Codec.Below(levels)";

    /// The C# type of the writer of the binary encoding.
    pub(crate) const PACKET_WRITER: &str = "ref global::ProtoPacket.Codecs.PacketWriter";

    /// The C# type of the writer of JSON.
    const JSON_WRITER: &str = "global::ProtoPacket.Codecs.JsonWriter";

    /// The C# type of the reader of JSON.
    const JSON_READER: &str = "ref global::System.Text.Json.Utf8JsonReader";

    /// The C# type of the bytes of an encoded value.
    pub(crate) const BYTES: &str = "global::System.ReadOnlySpan<byte>";
}

impl CSharpGenerator {
    //! Codec Members

    /// Creates the codec of the type with the C# `type_path` and the C# `type_ident`.
    pub(crate) fn codec_struct(&self, type_path: &str, type_ident: &str) -> Struct {
        let base: String = format!("{}.ICodec<{type_path}>", CSharpContext::CODECS);
        self.codec_struct_of(type_ident, base)
    }

    /// Creates the codec of the type with the C# `type_path` and the C# `type_ident`, which reads
    /// the refs with the C# `ref_path` too.
    pub(crate) fn ref_codec_struct(
        &self,
        type_path: &str,
        type_ident: &str,
        ref_path: &str,
    ) -> Struct {
        let base: String = format!(
            "{}.IRefCodec<{type_path}, {ref_path}>",
            CSharpContext::CODECS
        );
        self.codec_struct_of(type_ident, base)
    }

    /// Creates the codec of the type with the C# `type_ident` and the `base` interface.
    fn codec_struct_of(&self, type_ident: &str, base: String) -> Struct {
        Struct::from(self.codec_ident(type_ident))
            .with_comment(format!(" The codec of <see cref=\"{type_ident}\"/>."))
            .with_access(Access::Public)
            .with_modifier(Modifier::Readonly)
            .with_base_type(base)
    }

    /// Gets the C# statement that writes the C# `value` of the `value_type` with the `encoder`.
    ///
    /// # Note
    /// - A builder implements its encoder explicitly, so its encoder is called by the runtime.
    pub(crate) fn write_call(
        &self,
        form: ValueForm,
        encoder: &str,
        value_type: &str,
        value: &str,
    ) -> String {
        match form {
            ValueForm::Native => format!("{encoder}.Write(ref writer, {value}, levels)"),
            ValueForm::Builder => format!(
                "{}.Encoders.Write<{value_type}, {encoder}>(ref writer, {value}, levels)",
                CSharpContext::CODECS
            ),
        }
    }

    /// Creates the static property of a codec with the `name`, the `result` type and the `value`.
    pub(crate) fn codec_property(
        &self,
        name: &str,
        result: &str,
        value: &str,
        doc: &str,
    ) -> Property {
        Property::from((name, result))
            .with_comment(format!(" {doc}"))
            .with_access(Access::Public)
            .with_modifier(Modifier::Static)
            .with_expression(value)
    }

    /// Creates the `Size` property of a codec with the size of every value, or variable-size.
    pub(crate) fn codec_size(&self, size: Option<usize>) -> Property {
        let value: String = match size {
            Some(size) => size.to_string(),
            None => format!("{}.Codec.VariableSize", CSharpContext::CODECS),
        };
        self.codec_property(
            "Size",
            "int",
            &value,
            "Gets the size of every encoded value.",
        )
    }

    /// Creates the static function of a codec with the `name`, the `result` and the `params`.
    pub(crate) fn codec_function(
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
            .with_modifier(Modifier::Static)
    }

    /// Creates the `Write` function of a codec of the C# `type_path`, without its body.
    pub(crate) fn codec_write(&self, type_path: &str) -> Function {
        let params: [(&str, &str); 3] = [
            ("writer", Self::PACKET_WRITER),
            ("value", type_path),
            ("levels", "int"),
        ];
        self.codec_function(
            "Write",
            "void",
            &params,
            "Writes the <paramref name=\"value\"/>, with the <paramref name=\"levels\"/> left.",
        )
    }

    /// Creates the `Read` function of a codec of the C# `type_path`, without its body.
    pub(crate) fn codec_read(&self, type_path: &str) -> Function {
        let params: [(&str, &str); 2] = [("source", Self::BYTES), ("levels", "int")];
        self.codec_function(
            "Read",
            type_path,
            &params,
            "Reads a value from the <paramref name=\"source\"/>, with the <paramref \
             name=\"levels\"/> left.",
        )
    }

    /// Creates the `Compare` function of a codec of the C# `type_path`, without its body.
    pub(crate) fn codec_compare(&self, type_path: &str) -> Function {
        let params: [(&str, &str); 2] = [("x", type_path), ("y", type_path)];
        self.codec_function("Compare", "int", &params, "Compares the values.")
    }

    /// Creates the `AreEqual` function of a codec of the C# `type_path`, without its body.
    pub(crate) fn codec_are_equal(&self, type_path: &str) -> Function {
        let params: [(&str, &str); 2] = [("x", type_path), ("y", type_path)];
        self.codec_function(
            "AreEqual",
            "bool",
            &params,
            "Checks if the values are equal.",
        )
    }

    /// Creates the `Hash` function of a codec of the C# `type_path`, without its body.
    pub(crate) fn codec_hash(&self, type_path: &str) -> Function {
        let params: [(&str, &str); 1] = [("value", type_path)];
        self.codec_function(
            "Hash",
            "int",
            &params,
            "Gets the hash code of the <paramref name=\"value\"/>.",
        )
    }

    /// Creates the `WriteJson` function of a codec of the C# `type_path`, without its body.
    pub(crate) fn codec_write_json(&self, type_path: &str) -> Function {
        let params: [(&str, &str); 3] = [
            ("writer", Self::JSON_WRITER),
            ("value", type_path),
            ("levels", "int"),
        ];
        self.codec_function(
            "WriteJson",
            "void",
            &params,
            "Writes the JSON of the <paramref name=\"value\"/>, with the <paramref \
             name=\"levels\"/> left.",
        )
    }

    /// Creates the `ReadJson` function of a codec of the C# `type_path`, without its body.
    ///
    /// # Note
    /// - The reader is on the first token of the value, and is left on its last token.
    pub(crate) fn codec_read_json(&self, type_path: &str) -> Function {
        let params: [(&str, &str); 2] = [("reader", Self::JSON_READER), ("levels", "int")];
        self.codec_function(
            "ReadJson",
            type_path,
            &params,
            "Reads a value from the JSON of the <paramref name=\"reader\"/>, with the <paramref \
             name=\"levels\"/> left.",
        )
    }

    /// Creates the `WriteKey` function of a codec of the C# `type_path`, without its body.
    pub(crate) fn codec_write_key(&self, type_path: &str) -> Function {
        let params: [(&str, &str); 2] = [("writer", Self::JSON_WRITER), ("value", type_path)];
        self.codec_function(
            "WriteKey",
            "void",
            &params,
            "Writes the <paramref name=\"value\"/> as the name of a JSON property.",
        )
    }

    /// Creates the `ReadKey` function of a codec of the C# `type_path`, without its body.
    pub(crate) fn codec_read_key(&self, type_path: &str) -> Function {
        let params: [(&str, &str); 1] = [("key", Self::BYTES)];
        self.codec_function(
            "ReadKey",
            type_path,
            &params,
            "Reads a value from the name of a JSON property.",
        )
    }
}
