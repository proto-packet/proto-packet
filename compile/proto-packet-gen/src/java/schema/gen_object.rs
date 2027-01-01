use crate::escape;
use crate::java::{JavaGenerator, StoredField, ValueKind};
use crate::jvm::{CodecConstants, JvmFile, JvmNames};
use code_gen::WithStatements;
use code_gen::java::{
    Access, Field, Function, IfStatement, Modifier, Signature, Var, WithAccess, WithAnnotations,
    WithComments, WithModifiers, WithResult, WithVarParams,
};

/// The names of the parameters and locals of the generated functions.
pub(crate) struct Locals {
    pub(crate) bytes: String,
    pub(crate) start: String,
    pub(crate) end: String,
    pub(crate) levels: String,
    pub(crate) writer: String,
    pub(crate) reader: String,
    pub(crate) json: String,
    pub(crate) value: String,
    pub(crate) other: String,
    pub(crate) that: String,
    pub(crate) text: String,
    pub(crate) name: String,
    pub(crate) order: String,
    pub(crate) hash: String,
}

impl Locals {
    //! Construction

    /// Creates the names of the locals of the `file`.
    pub(crate) fn new(file: &JvmFile<'_>) -> Self {
        Self {
            bytes: file.local("bytes"),
            start: file.local("start"),
            end: file.local("end"),
            levels: file.local("levels"),
            writer: file.local("writer"),
            reader: file.local("reader"),
            json: file.local("json"),
            value: file.local("value"),
            other: file.local("other"),
            that: file.local("that"),
            text: file.local("text"),
            name: file.local("name"),
            order: file.local("order"),
            hash: file.local("hash"),
        }
    }

    /// Gets the name of the writer of a function whose parameter has the `name`.
    pub(crate) fn writer_beside(&self, name: &str) -> String {
        escape(self.writer.as_str(), self.writer == name)
    }

    /// Gets the levels left for a value in the type.
    pub(crate) fn below(&self) -> String {
        format!("{} - 1", self.levels)
    }
}

impl JavaGenerator {
    //! Constants

    /// Generates the `CODEC` constant of the type of the `file`, created by the `init`.
    pub(crate) fn gen_codec_field(&self, file: &JvmFile<'_>, init: String) -> Field {
        let java_type: String = format!("{}<{}>", file.rt("codec.Codec"), file.type_name());
        Field::from((Self::CODEC_FIELD, java_type))
            .with_comment(" The codec of the values, for the collections and the options of them.")
            .with_access(Access::Public)
            .with_modifier(Modifier::Static)
            .with_modifier(Modifier::Final)
            .with_initializer(init)
    }

    /// Generates the `CODEC` constant of the interface of the `file`, created by the `init`.
    ///
    /// # Note
    /// - A field of an interface is a public constant without its modifiers.
    pub(crate) fn gen_interface_codec_field(
        &self,
        file: &JvmFile<'_>,
        codec: &str,
        init: String,
    ) -> Field {
        Field::from((Self::CODEC_FIELD, format!("{codec}<{}>", file.type_name())))
            .with_comment(" The codec of the values, for the collections and the options of them.")
            .with_initializer(init)
    }

    /// Generates the private constants of the `constants`.
    pub(crate) fn gen_codec_constants(&self, constants: &CodecConstants) -> Vec<Field> {
        constants
            .constants()
            .into_iter()
            .map(|constant| {
                Field::from((constant.name.as_str(), constant.type_name.as_str()))
                    .with_access(Access::Private)
                    .with_modifier(Modifier::Static)
                    .with_modifier(Modifier::Final)
                    .with_initializer(constant.init)
            })
            .collect()
    }
}

impl JavaGenerator {
    //! Decoding

    /// Generates the static `decode` function that decodes a whole byte array.
    pub(crate) fn gen_decode_all(&self, file: &JvmFile<'_>, locals: &Locals) -> Function {
        let bytes: &str = locals.bytes.as_str();
        let mut function: Function = Function::from(
            Signature::from("decode")
                .with_result(file.type_name())
                .with_param(Var::from((bytes, "byte[]")))
                .with_throws(file.rt("DecodeException")),
        )
        .with_access(Access::Public)
        .with_modifier(Modifier::Static);
        function.add_comment(" Decodes a value.");
        function.add_comment("");
        function.add_comment(format!(" @param {bytes} the encoded value"));
        function.add_comment(" @return the value");
        function
            .add_comment(" @throws DecodeException if the bytes are not an encoding of a value");
        function.with_semi(format!(
            "return decode({bytes}, 0, {bytes}.length, {}.MAX_NESTED_LEVELS)",
            file.rt("Packet")
        ))
    }

    /// Creates the static `decode` function that decodes a value in a byte array.
    pub(crate) fn gen_decode_signature(&self, file: &JvmFile<'_>, locals: &Locals) -> Function {
        let mut function: Function = Function::from(
            Signature::from("decode")
                .with_result(file.type_name())
                .with_param(Var::from((locals.bytes.as_str(), "byte[]")))
                .with_param(Var::from((locals.start.as_str(), "int")))
                .with_param(Var::from((locals.end.as_str(), "int")))
                .with_param(Var::from((locals.levels.as_str(), "int")))
                .with_throws(file.rt("DecodeException")),
        )
        .with_access(Access::Public)
        .with_modifier(Modifier::Static);
        function.add_comment(" Decodes a value in the bytes.");
        function.add_comment("");
        function.add_comment(format!(" @param {} the bytes", locals.bytes));
        function.add_comment(format!(" @param {} the start of the value", locals.start));
        function.add_comment(format!(" @param {} the end of the value", locals.end));
        function.add_comment(format!(
            " @param {} the levels left for the value",
            locals.levels
        ));
        function.add_comment(" @return the value");
        function
            .add_comment(" @throws DecodeException if the bytes are not an encoding of a value");
        function
    }

    /// Creates the `encodeTo` function.
    pub(crate) fn gen_encode_signature(&self, file: &JvmFile<'_>, locals: &Locals) -> Function {
        Function::from(Signature::from("encodeTo").with_param(Var::from((
            locals.writer.as_str(),
            file.rt("Writer").as_str(),
        ))))
        .with_access(Access::Public)
        .with_annotation("Override")
    }
}

impl JavaGenerator {
    //! JSON

    /// Creates the `writeJson` function.
    pub(crate) fn gen_write_json_signature(&self, file: &JvmFile<'_>, locals: &Locals) -> Function {
        Function::from(Signature::from("writeJson").with_param(Var::from((
            locals.writer.as_str(),
            file.rt("json.JsonWriter").as_str(),
        ))))
        .with_access(Access::Public)
        .with_annotation("Override")
    }

    /// Generates the static `fromJson` function.
    pub(crate) fn gen_from_json(&self, file: &JvmFile<'_>, locals: &Locals) -> Function {
        let json: &str = locals.json.as_str();
        let reader: &str = locals.reader.as_str();
        let value: &str = locals.value.as_str();
        let json_reader: String = file.rt("json.JsonReader");
        let mut function: Function = Function::from(
            Signature::from("fromJson")
                .with_result(file.type_name())
                .with_param(Var::from((json, "String")))
                .with_throws(file.rt("json.JsonException")),
        )
        .with_access(Access::Public)
        .with_modifier(Modifier::Static);
        function.add_comment(" Reads a value from its JSON.");
        function.add_comment("");
        function.add_comment(format!(" @param {json} the JSON text"));
        function.add_comment(" @return the value");
        function.add_comment(" @throws JsonException if the text is not the JSON of a value");
        function
            .with_semi(format!(
                "{json_reader} {reader} = new {json_reader}({json})"
            ))
            .with_semi(format!("{} {value} = readJson({reader})", file.type_name()))
            .with_semi(format!("{reader}.end()"))
            .with_semi(format!("return {value}"))
    }

    /// Creates the static `readJson` function.
    pub(crate) fn gen_read_json_signature(&self, file: &JvmFile<'_>, locals: &Locals) -> Function {
        let reader: &str = locals.reader.as_str();
        let mut function: Function = Function::from(
            Signature::from("readJson")
                .with_result(file.type_name())
                .with_param(Var::from((reader, file.rt("json.JsonReader").as_str())))
                .with_throws(file.rt("json.JsonException")),
        )
        .with_access(Access::Public)
        .with_modifier(Modifier::Static);
        function.add_comment(" Reads the JSON of a value.");
        function.add_comment("");
        function.add_comment(format!(" @param {reader} the reader"));
        function.add_comment(" @return the value");
        function.add_comment(" @throws JsonException if the JSON is not a value");
        function
    }
}

impl JavaGenerator {
    //! Objects

    /// Generates the `equals` function of the `fields` and of the `extra` checks.
    pub(crate) fn gen_equals(
        &self,
        file: &JvmFile<'_>,
        locals: &Locals,
        fields: &[(StoredField, ValueKind)],
        extra: &[String],
    ) -> Function {
        let other: &str = locals.other.as_str();
        let that: &str = locals.that.as_str();
        let mut checks: Vec<String> =
            vec![format!("{other} instanceof {} {that}", file.type_name())];
        for (field, kind) in fields {
            let a: String = field.stored("this");
            let b: String = field.stored(that);
            if field.has_flag() {
                checks.push(format!("this.{0} == {that}.{0}", field.field.has()));
                checks.push(self.equal_values(kind, a.as_str(), b.as_str()));
            } else if field.field.is_optional {
                checks.push(format!(
                    "({a} == null ? {b} == null : {b} != null && {})",
                    self.equal_values(kind, a.as_str(), b.as_str())
                ));
            } else {
                checks.push(self.equal_values(kind, a.as_str(), b.as_str()));
            }
        }
        checks.extend(extra.iter().cloned());
        Function::from(
            Signature::from("equals")
                .with_result("boolean")
                .with_param(Var::from((other, "Object"))),
        )
        .with_access(Access::Public)
        .with_annotation("Override")
        .with_semi(format!("return {}", checks.join(" && ")))
    }

    /// Generates the `hashCode` function of the `fields` and of the `extra` hash codes.
    pub(crate) fn gen_hash_code(
        &self,
        locals: &Locals,
        fields: &[(StoredField, ValueKind)],
        extra: &[String],
    ) -> Function {
        let hash: &str = locals.hash.as_str();
        let mut function: Function = self
            .gen_public_function("hashCode", "int")
            .with_annotation("Override")
            .with_semi(format!("int {hash} = 1"));
        for (field, kind) in fields {
            let stored: String = field.stored("this");
            let value: String = self.hash_value(kind, stored.as_str());
            if field.has_flag() {
                function.add_semi(format!(
                    "{hash} = 31 * {hash} + Boolean.hashCode(this.{})",
                    field.field.has()
                ));
                function.add_semi(format!("{hash} = 31 * {hash} + {value}"));
            } else if field.field.is_optional {
                function.add_semi(format!(
                    "{hash} = 31 * {hash} + ({stored} == null ? 0 : {value})"
                ));
            } else {
                function.add_semi(format!("{hash} = 31 * {hash} + {value}"));
            }
        }
        for value in extra {
            function.add_semi(format!("{hash} = 31 * {hash} + {value}"));
        }
        function.with_semi(format!("return {hash}"))
    }

    /// Generates the `toString` function of the `fields`, and of the `extra` named values.
    ///
    /// # Note
    /// - The text is like the text of a record, with only the values that are present.
    pub(crate) fn gen_to_string(
        &self,
        file: &JvmFile<'_>,
        locals: &Locals,
        fields: &[(StoredField, ValueKind)],
        extra: &[(String, String)],
    ) -> Function {
        let text: &str = locals.text.as_str();
        let mut function: Function = self
            .gen_public_function("toString", "String")
            .with_annotation("Override")
            .with_semi(format!(
                "StringBuilder {text} = new StringBuilder(\"{}[\")",
                file.type_name()
            ));
        let has_optional: bool = fields
            .iter()
            .any(|(field, _): &(StoredField, ValueKind)| field.field.is_optional)
            || !extra.is_empty();
        let separator: String = file.local("separator");
        if has_optional {
            function.add_semi(format!("String {separator} = \"\""));
        }
        for (index, (field, kind)) in fields.iter().enumerate() {
            let label: String = format!("{}=", field.field.schema_name);
            let mut statements: Vec<String> = Vec::default();
            if has_optional {
                statements.push(format!("{text}.append({separator}).append(\"{label}\")"));
                statements.push(format!("{separator} = \", \""));
            } else if index == 0 {
                statements.push(format!("{text}.append(\"{label}\")"));
            } else {
                statements.push(format!("{text}.append(\", {label}\")"));
            }
            let stored: String = field.stored("this");
            statements.push(self.format_value(file, kind, stored.as_str(), text));
            if field.field.is_optional {
                let mut check: IfStatement = IfStatement::from(field.is_present("this"));
                let mut block: code_gen::Block = code_gen::Block::default();
                for statement in statements {
                    block.add_semi(statement);
                }
                check.set_success_statements(block);
                function.add_statement(check);
            } else {
                for statement in statements {
                    function.add_semi(statement);
                }
            }
        }
        for (label, value) in extra {
            let mut check: IfStatement = IfStatement::from(format!("!{value}.isEmpty()"));
            let mut block: code_gen::Block = code_gen::Block::default();
            block.add_semi(format!(
                "{text}.append({separator}).append(\"{label}=\").append({value})"
            ));
            check.set_success_statements(block);
            function.add_statement(check);
        }
        function.with_semi(format!("return {text}.append(']').toString()"))
    }
}
