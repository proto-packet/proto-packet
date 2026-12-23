use crate::jvm::{CodecConstants, JvmFile, JvmNames};
use crate::kotlin::KotlinGenerator;
use code_gen::kotlin::{
    Access, Function, Modifier, Property, Signature, Var, VarInit, WithAccess, WithAnnotations,
    WithComments, WithExpression, WithModifiers, WithResult, WithVarParams,
};
use code_gen::{Block, WithStatements};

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
    pub(crate) text: String,
    pub(crate) name: String,
    pub(crate) order: String,
    pub(crate) hash: String,
    pub(crate) ends: String,
    pub(crate) entry_start: String,
    pub(crate) entry_end: String,
    pub(crate) fields: String,
    pub(crate) unknown: String,
    pub(crate) tag_number: String,
    pub(crate) value_start: String,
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
            text: file.local("text"),
            name: file.local("name"),
            order: file.local("order"),
            hash: file.local("hash"),
            ends: file.local("ends"),
            entry_start: file.local("entryStart"),
            entry_end: file.local("entryEnd"),
            fields: file.local("fields"),
            unknown: file.local(KotlinGenerator::UNKNOWN_FIELDS),
            tag_number: file.local("tagNumber"),
            value_start: file.local("valueStart"),
        }
    }
}

impl Locals {
    //! Names

    /// Gets the levels left for a value in the type.
    pub(crate) fn below(&self) -> String {
        format!("{} - 1", self.levels)
    }

    /// Gets the name of the local of the value of a field with the `name`.
    ///
    /// # Note
    /// - A name of one of the `taken` locals gets trailing `_`s.
    pub(crate) fn field_local(
        &self,
        generator: &KotlinGenerator,
        name: &str,
        taken: &[&String],
    ) -> String {
        generator.free_name(name, taken.iter().map(|taken: &&String| taken.as_str()))
    }

    /// Gets the locals of a function that decodes the bytes of a struct.
    pub(crate) fn struct_decode_locals(&self) -> [&String; 7] {
        [
            &self.bytes,
            &self.start,
            &self.end,
            &self.levels,
            &self.ends,
            &self.entry_start,
            &self.entry_end,
        ]
    }

    /// Gets the locals of a function that decodes the bytes of a message.
    pub(crate) fn message_decode_locals(&self) -> [&String; 6] {
        [
            &self.bytes,
            &self.start,
            &self.end,
            &self.levels,
            &self.fields,
            &self.unknown,
        ]
    }

    /// Gets the locals of a function that reads the JSON of a struct or a message.
    pub(crate) fn read_json_locals(&self) -> [&String; 3] {
        [&self.reader, &self.name, &self.unknown]
    }
}

impl KotlinGenerator {
    //! Constants

    /// Generates the `CODEC` property of the type of the `file`, of the `codec` type and the
    /// `init`.
    pub(crate) fn gen_codec_property(
        &self,
        file: &JvmFile<'_>,
        codec: &str,
        init: String,
    ) -> Property {
        Property::from(Var::from((
            Self::CODEC_FIELD,
            format!("{codec}<{}>", file.type_name()),
        )))
        .with_comment(" The codec of the values, for the collections and the options of them.")
        .with_annotation(file.name("kotlin.jvm.JvmField"))
        .with_initializer(init)
    }

    /// Generates the private properties of the `constants`.
    pub(crate) fn gen_codec_constants(&self, constants: &CodecConstants) -> Vec<Property> {
        constants
            .constants()
            .into_iter()
            .map(|constant| {
                Property::from(Var::from((
                    constant.name.as_str(),
                    constant.type_name.as_str(),
                )))
                .with_access(Access::Private)
                .with_initializer(constant.init)
            })
            .collect()
    }
}

impl KotlinGenerator {
    //! Statics

    /// Creates a static function of a companion object with the `signature`.
    pub(crate) fn gen_static(&self, file: &JvmFile<'_>, signature: Signature) -> Function {
        Function::from(signature).with_annotation(file.name("kotlin.jvm.JvmStatic"))
    }

    /// Gets the annotation that declares the runtime exception with the `path` to Java.
    pub(crate) fn throws(&self, file: &JvmFile<'_>, path: &str) -> String {
        format!(
            "{}({}::class)",
            file.name("kotlin.jvm.Throws"),
            file.rt(path)
        )
    }

    /// Generates the static `decode` function that decodes a whole byte array.
    pub(crate) fn gen_decode_all(&self, file: &JvmFile<'_>, locals: &Locals) -> Function {
        let bytes: &str = locals.bytes.as_str();
        let function: Function = self.gen_static(
            file,
            Signature::from("decode")
                .with_result(file.type_name())
                .with_param(Var::from((bytes, file.kt("ByteArray")))),
        );
        function
            .with_comment(" Decodes a value from all of the `bytes`.")
            .with_comment("")
            .with_comment(" @throws DecodeException if the bytes are not an encoding of a value")
            .with_annotation(self.throws(file, "DecodeException"))
            .with_expression(format!(
                "decode({bytes}, 0, {bytes}.size, {}.MAX_NESTED_LEVELS)",
                file.rt("Packet")
            ))
    }

    /// Creates the static `decode` function that decodes a value in a byte array.
    pub(crate) fn gen_decode_signature(&self, file: &JvmFile<'_>, locals: &Locals) -> Function {
        let int: String = file.kt("Int");
        let function: Function = self.gen_static(
            file,
            Signature::from("decode")
                .with_result(file.type_name())
                .with_param(Var::from((locals.bytes.as_str(), file.kt("ByteArray"))))
                .with_param(Var::from((locals.start.as_str(), int.as_str())))
                .with_param(Var::from((locals.end.as_str(), int.as_str())))
                .with_param(Var::from((locals.levels.as_str(), int.as_str()))),
        );
        function
            .with_comment(format!(
                " Decodes a value from the `{}` from the `{}` to the `{}`.",
                locals.bytes, locals.start, locals.end
            ))
            .with_comment("")
            .with_comment(format!(
                " The `{}` are the levels left for the value.",
                locals.levels
            ))
            .with_comment("")
            .with_comment(" @throws DecodeException if the bytes are not an encoding of a value")
            .with_annotation(self.throws(file, "DecodeException"))
    }

    /// Creates the `encodeTo` function.
    pub(crate) fn gen_encode_signature(&self, file: &JvmFile<'_>, locals: &Locals) -> Function {
        Function::from(Signature::from("encodeTo").with_param(Var::from((
            locals.writer.as_str(),
            file.rt("Writer").as_str(),
        ))))
        .with_modifier(Modifier::Override)
    }
}

impl KotlinGenerator {
    //! JSON

    /// Creates the `writeJson` function.
    pub(crate) fn gen_write_json_signature(&self, file: &JvmFile<'_>, locals: &Locals) -> Function {
        Function::from(Signature::from("writeJson").with_param(Var::from((
            locals.writer.as_str(),
            file.rt("json.JsonWriter").as_str(),
        ))))
        .with_modifier(Modifier::Override)
    }

    /// Generates the static `fromJson` function.
    pub(crate) fn gen_from_json(&self, file: &JvmFile<'_>, locals: &Locals) -> Function {
        let json: &str = locals.json.as_str();
        let reader: &str = locals.reader.as_str();
        let value: &str = locals.value.as_str();
        let json_reader: String = file.rt("json.JsonReader");
        self.gen_static(
            file,
            Signature::from("fromJson")
                .with_result(file.type_name())
                .with_param(Var::from((json, file.kt("String")))),
        )
        .with_comment(" Reads a value from its `json` text.")
        .with_comment("")
        .with_comment(" @throws JsonException if the text is not the JSON of a value")
        .with_annotation(self.throws(file, "json.JsonException"))
        .with_statement(VarInit::from((
            Var::from((reader, json_reader.as_str())),
            format!("{json_reader}({json})"),
        )))
        .with_statement(VarInit::from((
            Var::from((value, file.type_name())),
            format!("readJson({reader})"),
        )))
        .with_literal(format!("{reader}.end()"))
        .with_literal(format!("return {value}"))
    }

    /// Creates the static `readJson` function.
    pub(crate) fn gen_read_json_signature(&self, file: &JvmFile<'_>, locals: &Locals) -> Function {
        self.gen_static(
            file,
            Signature::from("readJson")
                .with_result(file.type_name())
                .with_param(Var::from((
                    locals.reader.as_str(),
                    file.rt("json.JsonReader").as_str(),
                ))),
        )
        .with_comment(" Reads the JSON of a value from the `reader`.")
        .with_comment("")
        .with_comment(" @throws JsonException if the JSON is not a value")
        .with_annotation(self.throws(file, "json.JsonException"))
    }
}

impl KotlinGenerator {
    //! Objects

    /// Creates an overriding function with the `name`, the `params` and the `result`.
    pub(crate) fn gen_override(&self, name: &str, params: Vec<Var>, result: String) -> Function {
        let mut signature: Signature = Signature::from(name).with_result(result);
        for param in params {
            signature.add_param(param);
        }
        Function::from(signature).with_modifier(Modifier::Override)
    }

    /// Generates the `compareTo` function of a message or a variant, which compares the bytes.
    pub(crate) fn gen_compare_encoded(&self, file: &JvmFile<'_>, locals: &Locals) -> Function {
        let other: &str = locals.other.as_str();
        self.gen_override(
            "compareTo",
            vec![Var::from((other, file.type_name()))],
            file.kt("Int"),
        )
        .with_expression(format!(
            "{}.compareBytes(this.encode(), {other}.encode())",
            file.rt("codec.Messages")
        ))
    }

    /// Generates the `equals` function of the type with the `name` and the `checks`.
    pub(crate) fn gen_equals(
        &self,
        file: &JvmFile<'_>,
        locals: &Locals,
        name: &str,
        checks: Vec<String>,
    ) -> Function {
        let other: &str = locals.other.as_str();
        let mut all: Vec<String> = vec![format!("{other} is {name}")];
        all.extend(checks);
        self.gen_override(
            "equals",
            vec![Var::from((other, format!("{}?", file.kt("Any"))))],
            file.kt("Boolean"),
        )
        .with_expression(all.join(" && "))
    }

    /// Generates the `hashCode` function of the `hashes`.
    pub(crate) fn gen_hash_code(
        &self,
        file: &JvmFile<'_>,
        locals: &Locals,
        hashes: Vec<String>,
    ) -> Function {
        let hash: &str = locals.hash.as_str();
        let int: String = file.kt("Int");
        let function: Function = self.gen_override("hashCode", vec![], int.clone());
        if hashes.is_empty() {
            return function.with_expression("0");
        }
        let mut function: Function = function
            .with_statement(VarInit::from((Var::from((hash, int.as_str())), "1")).with_mutable());
        for value in hashes {
            function.add_literal(format!("{hash} = 31 * {hash} + {value}"));
        }
        function.with_literal(format!("return {hash}"))
    }

    /// Generates the `toString` function of the type with the `name` and the `parts`.
    ///
    /// # Note
    /// - Each part is a label and the statements that append its value to the text.
    /// - The text is like the text of a data class. (ex: `Point(x=1, y=2)`)
    pub(crate) fn gen_to_string(
        &self,
        file: &JvmFile<'_>,
        locals: &Locals,
        name: &str,
        parts: Vec<(String, Block)>,
    ) -> Function {
        let text: &str = locals.text.as_str();
        let string_builder: String = file.name("kotlin.text.StringBuilder");
        let mut function: Function = self
            .gen_override("toString", vec![], file.kt("String"))
            .with_statement(VarInit::from((
                Var::from((text, string_builder.as_str())),
                format!("{string_builder}(\"{name}(\")"),
            )));
        for (index, (label, block)) in parts.into_iter().enumerate() {
            let separator: &str = if index == 0 { "" } else { ", " };
            function.add_literal(format!("{text}.append(\"{separator}{label}=\")"));
            for statement in Vec::from(block) {
                function.add_boxed_statement(statement);
            }
        }
        function.with_literal(format!("return {text}.append(')').toString()"))
    }
}
