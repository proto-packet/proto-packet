use crate::csharp::CSharpGenerator;
use code_gen::WithStatements;
use code_gen::csharp::{
    Access, Class, Function, Modifier, Signature, WithAccess, WithBaseTypes, WithComments,
    WithFunctions, WithModifiers, WithVarParams,
};

impl CSharpGenerator {
    //! Class Members

    /// Creates the class of a struct, a message or a variant with the C# `type_ident`.
    ///
    /// # Note
    /// - The class is equatable and comparable with the class with the C# `type_path`.
    pub(crate) fn packet_class(&self, type_path: &str, type_ident: &str) -> Class {
        Class::from(type_ident)
            .with_access(Access::Public)
            .with_modifier(Modifier::Partial)
            .with_base_type(format!("global::System.IEquatable<{type_path}>"))
            .with_base_type(format!("global::System.IComparable<{type_path}>"))
    }

    /// Adds the functions of every struct, message and variant to the `class`.
    ///
    /// # Note
    /// - The class has the C# `type_path`, and its codec has the C# `codec_path`.
    pub(crate) fn add_class_members(&self, class: &mut Class, type_path: &str, codec_path: &str) {
        let generics: String = format!("<{type_path}, {codec_path}>");
        for function in self.encoding_functions(type_path, generics.as_str()) {
            class.add_function(function);
        }
        for function in self.equality_functions(type_path, codec_path) {
            class.add_function(function);
        }
        for function in self.operator_functions(type_path) {
            class.add_function(function);
        }
    }

    /// Creates the functions that encode and decode the type with the C# `type_path`.
    ///
    /// # Note
    /// - The `generics` are the type arguments of the functions of the runtime.
    fn encoding_functions(&self, type_path: &str, generics: &str) -> Vec<Function> {
        let packet: &str = "global::ProtoPacket.Packet";
        let bytes: &str = Self::BYTES;
        vec![
            self.class_function("Encode", "byte[]", &[], "Encodes the value.")
                .with_semi(format!("return {packet}.Encode{generics}(this)")),
            self.class_function(
                "Encode",
                "void",
                &[("target", "global::System.Buffers.IBufferWriter<byte>")],
                "Encodes the value to the <paramref name=\"target\"/>.",
            )
            .with_semi(format!("{packet}.Encode{generics}(this, target)")),
            self.class_function(
                "Decode",
                type_path,
                &[("source", bytes)],
                "Decodes a value from the <paramref name=\"source\"/>.",
            )
            .with_modifier(Modifier::Static)
            .with_semi(format!("return {packet}.Decode{generics}(source)")),
            self.class_function("ToJson", "string", &[], "Gets the JSON text of the value.")
                .with_semi(format!("return {packet}.ToJson{generics}(this)")),
            self.class_function(
                "FromJson",
                type_path,
                &[("json", "string")],
                "Reads a value from the <paramref name=\"json\"/> text.",
            )
            .with_modifier(Modifier::Static)
            .with_semi(format!("return {packet}.FromJson{generics}(json)")),
            self.class_function(
                "FromJson",
                type_path,
                &[("json", bytes)],
                "Reads a value from the UTF-8 <paramref name=\"json\"/> text.",
            )
            .with_modifier(Modifier::Static)
            .with_semi(format!("return {packet}.FromJson{generics}(json)")),
        ]
    }

    /// Creates the functions that compare the type with the C# `type_path` with its codec.
    ///
    /// # Note
    /// - The codec has the C# `codec_path`.
    fn equality_functions(&self, type_path: &str, codec_path: &str) -> Vec<Function> {
        let nullable: String = format!("{type_path}?");
        vec![
            self.class_function(
                "Equals",
                "bool",
                &[("other", nullable.as_str())],
                "Checks if the value equals the <paramref name=\"other\"/> value.",
            )
            .with_semi(format!(
                "return other is not null && {codec_path}.AreEqual(this, other)"
            )),
            self.class_function(
                "Equals",
                "bool",
                &[("obj", "object?")],
                "Checks if the value equals the <paramref name=\"obj\"/> value.",
            )
            .with_modifier(Modifier::Override)
            .with_semi(format!(
                "return obj is {type_path} other && {codec_path}.AreEqual(this, other)"
            )),
            self.class_function(
                "GetHashCode",
                "int",
                &[],
                "Gets the hash code of the value.",
            )
            .with_modifier(Modifier::Override)
            .with_semi(format!("return {codec_path}.Hash(this)")),
            self.class_function(
                "CompareTo",
                "int",
                &[("other", nullable.as_str())],
                "Compares the value to the <paramref name=\"other\"/> value, where <c>null</c> \
                 is first.",
            )
            .with_semi(format!(
                "return other is null ? 1 : {codec_path}.Compare(this, other)"
            )),
            self.class_function(
                "ToString",
                "string",
                &[],
                "Gets the JSON text of the value.",
            )
            .with_modifier(Modifier::Override)
            .with_semi("return ToJson()"),
        ]
    }

    /// Creates the operators of the type with the C# `type_path`.
    fn operator_functions(&self, type_path: &str) -> Vec<Function> {
        let nullable: String = format!("{type_path}?");
        let params: [(&str, &str); 2] = [("left", nullable.as_str()), ("right", nullable.as_str())];
        let compare: &str = "global::ProtoPacket.Packet.Compare(left, right)";
        let operators: [(&str, String, &str); 6] = [
            (
                "==",
                "left is null ? right is null : left.Equals(right)".to_string(),
                "Checks if the values are equal.",
            ),
            (
                "!=",
                "!(left == right)".to_string(),
                "Checks if the values aren't equal.",
            ),
            (
                "<",
                format!("{compare} < 0"),
                "Checks if the left value is less.",
            ),
            (
                "<=",
                format!("{compare} <= 0"),
                "Checks if the left value is less or equal.",
            ),
            (
                ">",
                format!("{compare} > 0"),
                "Checks if the left value is greater.",
            ),
            (
                ">=",
                format!("{compare} >= 0"),
                "Checks if the left value is greater or equal.",
            ),
        ];
        operators
            .into_iter()
            .map(|(operator, result, doc): (&str, String, &str)| {
                self.class_function(
                    format!("operator {operator}").as_str(),
                    "bool",
                    &params,
                    doc,
                )
                .with_modifier(Modifier::Static)
                .with_semi(format!("return {result}"))
            })
            .collect()
    }

    /// Creates the public function of a class with the `name`, the `result` and the `params`.
    fn class_function(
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
