use crate::java::{JavaGenerator, Locals, Primitive, ValueKind};
use crate::jvm::{CodecConstants, Form, JvmFile, JvmNames};
use crate::{Docs, GenError};
use code_gen::java::{
    Access, Constructor, Function, IfStatement, Interface, Modifier, Record, Signature, SwitchCase,
    SwitchStatement, Var, WithAccess, WithAnnotations, WithComments, WithConstructors, WithFields,
    WithFunctions, WithImplements, WithModifiers, WithNestedTypes, WithResult, WithVarParams,
};
use code_gen::{Block, WithStatements};
use proto_packet_tree::{ModPath, TypeDec, TypeTag, Variant, VariantCase, WithCaseName};

/// A case of a variant, with its names in Java.
pub(crate) struct JavaCase<'a> {
    /// The case.
    pub(crate) case: &'a VariantCase,

    /// The name of its record.
    pub(crate) name: String,

    /// The kind of its value, if it has one.
    pub(crate) kind: Option<ValueKind>,

    /// The codec constants of its record.
    pub(crate) constants: CodecConstants,
}

impl JavaCase<'_> {
    //! Properties

    /// Gets the tag number.
    pub(crate) fn tag_number(&self) -> u16 {
        self.case.tag_number().get()
    }

    /// Gets the name in the schema, which JSON uses.
    pub(crate) fn schema_name(&self) -> &str {
        self.case.case_name().value()
    }

    /// Gets the name of its record, without the `_` that keeps it from a conflict.
    pub(crate) fn pascal(&self) -> &str {
        self.name
            .strip_suffix(crate::ESCAPE)
            .unwrap_or(self.name.as_str())
    }
}

impl JavaGenerator {
    //! Variant

    /// Generates the interface of the `variant`, with a record for each case.
    pub(crate) fn gen_variant(
        &self,
        file: &JvmFile<'_>,
        mod_path: &ModPath,
        type_dec: &TypeDec,
        variant: &Variant,
    ) -> Result<Interface, GenError> {
        let locals: Locals = Locals::new(file);
        let cases: Vec<JavaCase<'_>> = self.java_cases(file, mod_path, type_dec, variant)?;

        let name: &str = file.type_name();
        let mut interface: Interface = Interface::from(name)
            .with_access(Access::Public)
            .with_modifier(Modifier::Sealed)
            .with_extends(file.rt("Packet"))
            .with_extends(format!("Comparable<{name}>"))
            .with_extends(self.form_name(file, type_dec, Form::View));
        interface.add_field(self.gen_interface_codec_field(
            file,
            file.rt("codec.Codec").as_str(),
            format!(
                "{}.variant({name}::decode, {}::validate, {name}::readJson)",
                file.rt("codec.Named"),
                self.form_name(file, type_dec, Form::Ref)
            ),
        ));
        interface.add_signature_dec(
            code_gen::java::SignatureDec::from(Signature::from("tagNumber").with_result("int"))
                .with_comment(" Gets the tag number of the case.")
                .with_comment("")
                .with_comment(" @return the tag number"),
        );
        for function in self.gen_native_case_getters(file, &locals, &cases) {
            interface.add_function(function);
        }
        interface.add_function(
            self.gen_variant_compare(file, &locals, &cases)
                .with_access(Access::Package)
                .with_modifier(Modifier::Default),
        );
        interface.add_function(
            self.gen_decode_all(file, &locals)
                .with_access(Access::Package),
        );
        interface.add_function(
            self.gen_variant_decode(file, &locals, &cases)
                .with_access(Access::Package),
        );
        interface.add_function(
            self.gen_from_json(file, &locals)
                .with_access(Access::Package),
        );
        interface.add_function(
            self.gen_variant_read_json(file, &locals, &cases)
                .with_access(Access::Package),
        );
        for case in &cases {
            interface.add_nested_type(self.gen_case_record(file, &locals, case));
        }
        interface.add_nested_type(self.gen_unrecognized_case(file, &locals, &cases));
        self.add_type_docs(file, &mut interface, type_dec, &[]);
        Ok(interface)
    }

    /// Gets the cases of the `variant`, with their names and the kinds of their values.
    ///
    /// # Note
    /// - A codec that isn't a constant is a constant of the record of its case.
    pub(crate) fn java_cases<'a>(
        &self,
        file: &JvmFile<'_>,
        mod_path: &ModPath,
        type_dec: &TypeDec,
        variant: &'a Variant,
    ) -> Result<Vec<JavaCase<'a>>, GenError> {
        let names: Vec<String> = self.variant_case_names(mod_path, type_dec, variant.cases())?;
        Ok(variant
            .cases()
            .iter()
            .zip(names)
            .map(|(case, name): (&'a VariantCase, String)| {
                let constants: CodecConstants = CodecConstants::default();
                let kind: Option<ValueKind> = case.type_tag().map(|type_tag: &TypeTag| match self
                    .value_kind(file, &constants, "VALUE", type_tag)
                {
                    ValueKind::Codec(codec) if constants.contains(codec.as_str()) => {
                        ValueKind::Codec(format!("{name}.{codec}"))
                    }
                    kind => kind,
                });
                JavaCase {
                    case,
                    name,
                    kind,
                    constants,
                }
            })
            .collect())
    }

    /// Gets the stored value of the `value` of the value type of a case.
    pub(crate) fn case_stored(&self, kind: &ValueKind, value: &str) -> String {
        match kind {
            ValueKind::Primitive(primitive) if primitive.is_time() => {
                format!("{value}.{}()", primitive.time_accessor())
            }
            _ => value.to_string(),
        }
    }

    /// Gets the value of the value type of a case of the `stored` value.
    pub(crate) fn case_value(&self, file: &JvmFile<'_>, kind: &ValueKind, stored: &str) -> String {
        match kind {
            ValueKind::Primitive(primitive) => primitive.to_value(file, stored),
            _ => stored.to_string(),
        }
    }
}

impl JavaGenerator {
    //! Variant: Cases

    /// Generates the record of the `case`.
    fn gen_case_record(&self, file: &JvmFile<'_>, locals: &Locals, case: &JavaCase) -> Record {
        let writer: &str = locals.writer.as_str();
        let tag_number: u16 = case.tag_number();
        let mut record: Record = Record::from(case.name.as_str()).with_implements(file.type_name());
        let docs: Docs = Docs::of_member(case.case);
        self.add_comments_or(
            &mut record,
            docs.comments(),
            format!("The <code>{}</code> case.", case.schema_name()).as_str(),
        );
        let mut encode: Function = self
            .gen_encode_signature(file, locals)
            .with_semi(format!("{writer}.enter()"))
            .with_semi(format!("{writer}.writeShort({tag_number})"));
        let mut write_json: Function = self.gen_write_json_signature(file, locals);
        if let Some(kind) = &case.kind {
            let type_tag: &TypeTag = case.case.type_tag().expect("a case with a value");
            let value: &str = locals.value.as_str();
            let value_type: String = self.value_type(file, type_tag);
            record.add_param(Var::from((value, value_type.as_str())));
            record.add_comment("");
            record.add_comment(format!(" @param {value} the value"));
            for field in self.gen_codec_constants(&case.constants) {
                record.add_field(field);
            }
            if let Some(constructor) = self.gen_case_constructor(file, locals, case, type_tag) {
                record.add_constructor(constructor);
            }
            let stored: String = self.case_stored(kind, format!("this.{value}").as_str());
            encode.add_semi(self.encode_value(kind, stored.as_str(), writer));
            write_json.add_semi(format!("{writer}.beginObject()"));
            write_json.add_semi(format!("{writer}.name(\"{}\")", case.schema_name()));
            write_json.add_semi(self.write_json_value(
                file,
                kind,
                type_tag,
                stored.as_str(),
                writer,
            ));
            write_json.add_semi(format!("{writer}.endObject()"));
        } else {
            write_json.add_semi(format!("{writer}.value(\"{}\")", case.schema_name()));
        }
        if docs.is_deprecated() {
            self.add_deprecated(&mut record);
        }
        record.add_function(
            self.gen_public_function("tagNumber", "int")
                .with_annotation("Override")
                .with_semi(format!("return {tag_number}")),
        );
        record.add_function(encode.with_semi(format!("{writer}.exit()")));
        record.add_function(write_json);
        if let Some(kind) = &case.kind {
            for function in self.gen_case_object_functions(file, locals, case, kind) {
                record.add_function(function);
            }
        }
        record
    }

    /// Generates the compact constructor of the record of the `case`, if its value needs one.
    fn gen_case_constructor(
        &self,
        file: &JvmFile<'_>,
        locals: &Locals,
        case: &JavaCase,
        type_tag: &TypeTag,
    ) -> Option<Constructor> {
        let value: &str = locals.value.as_str();
        let statement: String = match Primitive::of(type_tag) {
            Some(Primitive::F32 | Primitive::F64) => format!(
                "{value} = {}",
                Primitive::of(type_tag)?.to_stored(file, value)
            ),
            Some(primitive) if primitive.is_time() => {
                format!("{}.requireNonNull({value})", file.util("Objects"))
            }
            Some(_) => return None,
            None => format!("{value} = {}", self.stored_ref(file, type_tag, value)),
        };
        let mut constructor: Constructor = Constructor::from(case.name.as_str())
            .with_access(Access::Public)
            .with_compact(true)
            .with_comment(" Creates the case.")
            .with_comment("")
            .with_comment(format!(" @param {value} the value"));
        constructor.add_semi(statement);
        Some(constructor)
    }

    /// Generates the `equals`, `hashCode` and `toString` functions of the record of the `case`.
    ///
    /// # Note
    /// - A record has an `equals` of its own, but Android's build tools compare its floats with `==`,
    ///   where a NaN isn't equal to itself.
    fn gen_case_object_functions(
        &self,
        file: &JvmFile<'_>,
        locals: &Locals,
        case: &JavaCase,
        kind: &ValueKind,
    ) -> Vec<Function> {
        let value: &str = locals.value.as_str();
        let other: &str = locals.other.as_str();
        let that: &str = locals.that.as_str();
        let text: &str = locals.text.as_str();
        let this_value: String = format!("this.{value}");
        let that_value: String = format!("{that}.{value}");
        let mut functions: Vec<Function> = Vec::default();
        if matches!(
            kind,
            ValueKind::Codec(_) | ValueKind::Primitive(Primitive::F32 | Primitive::F64)
        ) {
            functions.push(
                Function::from(
                    Signature::from("equals")
                        .with_result("boolean")
                        .with_param(Var::from((other, "Object"))),
                )
                .with_access(Access::Public)
                .with_annotation("Override")
                .with_semi(format!(
                    "return {other} instanceof {} {that} && {}",
                    case.name,
                    self.equal_values(kind, this_value.as_str(), that_value.as_str())
                )),
            );
            functions.push(
                self.gen_public_function("hashCode", "int")
                    .with_annotation("Override")
                    .with_semi(format!(
                        "return {}",
                        self.hash_value(kind, this_value.as_str())
                    )),
            );
        }
        let stored: String = self.case_stored(kind, this_value.as_str());
        functions.push(
            self.gen_public_function("toString", "String")
                .with_annotation("Override")
                .with_semi(format!(
                    "StringBuilder {text} = new StringBuilder(\"{}[{value}=\")",
                    case.name
                ))
                .with_semi(self.format_value(file, kind, stored.as_str(), text))
                .with_semi(format!("return {text}.append(']').toString()")),
        );
        functions
    }

    /// Generates the record of the cases the variant doesn't know.
    fn gen_unrecognized_case(
        &self,
        file: &JvmFile<'_>,
        locals: &Locals,
        cases: &[JavaCase],
    ) -> Record {
        let writer: &str = locals.writer.as_str();
        let value: &str = locals.value.as_str();
        let tag_number: String = file.local("tagNumber");
        let byte_list: String = file.rt("types.ByteList");
        let known: String = cases
            .iter()
            .map(|case: &JavaCase| format!(", {}", case.tag_number()))
            .collect();
        Record::from(Self::UNRECOGNIZED)
            .with_implements(file.type_name())
            .with_comment(" A case the variant doesn't know, which keeps its bytes to write back.")
            .with_comment("")
            .with_comment(format!(" @param {tag_number} the tag number"))
            .with_comment(format!(" @param {value} the encoded value"))
            .with_param(Var::from((tag_number.as_str(), "int")))
            .with_param(Var::from((value, byte_list.as_str())))
            .with_constructor(
                Constructor::from(Self::UNRECOGNIZED)
                    .with_access(Access::Public)
                    .with_compact(true)
                    .with_comment(" Creates the case.")
                    .with_comment("")
                    .with_comment(format!(" @param {tag_number} the tag number"))
                    .with_comment(format!(" @param {value} the encoded value"))
                    .with_comment(
                        " @throws IllegalArgumentException if the tag number is not from 1 to \
                         65535, or is known",
                    )
                    .with_semi(format!(
                        "{}.checkUnrecognized({tag_number}{known})",
                        file.rt("codec.Named")
                    ))
                    .with_semi(format!(
                        "{value} = {}.requireNonNull({value})",
                        file.util("Objects")
                    )),
            )
            .with_function(
                self.gen_encode_signature(file, locals)
                    .with_semi(format!("{writer}.enter()"))
                    .with_semi(format!("{writer}.writeShort(this.{tag_number})"))
                    .with_semi(format!("this.{value}.writeTo({writer})"))
                    .with_semi(format!("{writer}.exit()")),
            )
            .with_function(
                self.gen_write_json_signature(file, locals)
                    .with_semi(format!("{writer}.beginObject()"))
                    .with_semi(format!(
                        "{writer}.name(Integer.toString(this.{tag_number}))"
                    ))
                    .with_semi(format!("this.{value}.writeBase64({writer})"))
                    .with_semi(format!("{writer}.endObject()")),
            )
    }
}

impl JavaGenerator {
    //! Variant: Order

    /// Generates the `compareTo` function of a variant, which compares the cases and their values.
    ///
    /// # Note
    /// - A variant is ordered by its bytes, as Rust orders it, but the variants aren't written.
    /// - So the tag numbers are compared by their bytes, and then the values of the same case.
    fn gen_variant_compare(
        &self,
        file: &JvmFile<'_>,
        locals: &Locals,
        cases: &[JavaCase],
    ) -> Function {
        let other: &str = locals.other.as_str();
        let order: &str = locals.order.as_str();
        let value: &str = locals.value.as_str();
        let case_value: String = file.local("a");
        let mut switch: SwitchStatement = SwitchStatement::from("this").with_return(true);
        for case in cases {
            let label: String = format!("{} {case_value}", case.name);
            let compare: String = match &case.kind {
                Some(kind) => {
                    let type_tag: &TypeTag = case.case.type_tag().expect("a case with a value");
                    let a: String =
                        self.case_stored(kind, format!("{case_value}.{value}()").as_str());
                    let b: String = self.case_stored(
                        kind,
                        format!("(({}) {other}).{value}()", case.name).as_str(),
                    );
                    self.compare_encoded(file, kind, type_tag, a.as_str(), b.as_str())
                }
                None => "0".to_string(),
            };
            switch.add_switch_case(SwitchCase::from(label).with_expression(compare));
        }
        switch.add_switch_case(
            SwitchCase::from(format!("{} {case_value}", Self::UNRECOGNIZED)).with_expression(
                format!(
                    "{case_value}.{value}().compareUnsigned((({}) {other}).{value}())",
                    Self::UNRECOGNIZED
                ),
            ),
        );
        self.gen_compare_signature(file, locals)
            .with_semi(format!(
                "int {order} = {}.compareTags(this.tagNumber(), {other}.tagNumber())",
                file.rt("codec.Messages")
            ))
            .with_statement(
                IfStatement::from(format!("{order} != 0"))
                    .with_success_statements(Block::default().with_semi(format!("return {order}"))),
            )
            .with_statement(switch)
    }
}

impl JavaGenerator {
    //! Variant: Decoding

    /// Generates the static `decode` function of a variant.
    fn gen_variant_decode(
        &self,
        file: &JvmFile<'_>,
        locals: &Locals,
        cases: &[JavaCase],
    ) -> Function {
        let bytes: &str = locals.bytes.as_str();
        let end: &str = locals.end.as_str();
        let read: String = file.rt("codec.Read");
        let tag_number: String = file.local("tagNumber");
        let value_start: String = file.local("valueStart");
        let below: String = locals.below();
        let mut switch: SwitchStatement =
            SwitchStatement::from(tag_number.as_str()).with_return(true);
        for case in cases {
            let mut switch_case: SwitchCase = SwitchCase::from(case.tag_number().to_string());
            let created: String = match &case.kind {
                Some(kind) => {
                    if let Some(size) = self.checked_size(kind) {
                        switch_case
                            .add_semi(format!("{read}.checkSize({value_start}, {end}, {size})"));
                    }
                    let decoded: String = self.decode_value(
                        file,
                        kind,
                        bytes,
                        value_start.as_str(),
                        end,
                        below.as_str(),
                    );
                    format!(
                        "new {}({})",
                        case.name,
                        self.case_value(file, kind, decoded.as_str())
                    )
                }
                None => {
                    switch_case.add_semi(format!("{read}.checkSize({value_start}, {end}, 0)"));
                    format!("new {}()", case.name)
                }
            };
            switch.add_switch_case(switch_case.with_expression(created));
        }
        switch.add_switch_case(SwitchCase::default().with_expression(format!(
            "new {}({tag_number}, {}.copyOf({bytes}, {value_start}, {end}))",
            Self::UNRECOGNIZED,
            file.rt("types.ByteList")
        )));
        self.gen_decode_signature(file, locals)
            .with_semi(format!("{read}.checkLevels({})", locals.levels))
            .with_semi(format!(
                "int {tag_number} = {read}.variantTag({bytes}, {}, {end})",
                locals.start
            ))
            .with_semi(format!("int {value_start} = {} + 2", locals.start))
            .with_statement(switch)
    }
}

impl JavaGenerator {
    //! Variant: JSON

    /// Generates the static `readJson` function of a variant.
    ///
    /// # Note
    /// - A case without a value is its name, and any case is an object with its name as its key.
    /// - A case is also read by its tag number and the base-64 of its bytes.
    fn gen_variant_read_json(
        &self,
        file: &JvmFile<'_>,
        locals: &Locals,
        cases: &[JavaCase],
    ) -> Function {
        let reader: &str = locals.reader.as_str();
        let value: &str = locals.value.as_str();
        let name: &str = locals.name.as_str();
        let json: String = file.rt("codec.Json");
        let tag_number: String = file.local("tagNumber");

        let mut names: SwitchStatement = SwitchStatement::from(name);
        let mut keys: SwitchStatement = SwitchStatement::from(name);
        for case in cases {
            let label: String = format!("\"{}\"", case.schema_name());
            let tag_label: String = format!("\"{}\"", case.tag_number());
            match &case.kind {
                Some(kind) => {
                    let type_tag: &TypeTag = case.case.type_tag().expect("a case with a value");
                    let read: String = self.read_json_value(file, kind, type_tag, reader);
                    keys.add_switch_case(SwitchCase::from(label).with_semi(format!(
                        "{value} = new {}({})",
                        case.name,
                        self.case_value(file, kind, read.as_str())
                    )));
                    keys.add_switch_case(SwitchCase::from(tag_label).with_semi(format!(
                        "{value} = new {}({json}.decodeBytes({reader}, {}))",
                        case.name,
                        self.kind_codec(file, kind, type_tag)
                    )));
                }
                None => {
                    names.add_switch_case(
                        SwitchCase::from(label.as_str())
                            .with_semi(format!("{value} = new {}()", case.name)),
                    );
                    keys.add_switch_case(
                        SwitchCase::from(label)
                            .with_semi(format!("{reader}.nextNull()"))
                            .with_semi(format!("{value} = new {}()", case.name)),
                    );
                    keys.add_switch_case(
                        SwitchCase::from(tag_label)
                            .with_semi(format!("{json}.readEmptyBytes({reader})"))
                            .with_semi(format!("{value} = new {}()", case.name)),
                    );
                }
            }
        }
        names.add_switch_case(
            SwitchCase::default().with_semi(format!("throw {json}.unknownCase({reader}, {name})")),
        );
        keys.add_switch_case(
            SwitchCase::default()
                .with_semi(format!(
                    "int {tag_number} = {json}.unrecognizedTag({reader}, {name})"
                ))
                .with_semi(format!(
                    "{value} = new {}({tag_number}, {}.wrap({json}.readBase64({reader})))",
                    Self::UNRECOGNIZED,
                    file.rt("types.ByteList")
                )),
        );
        let text: Block = if cases.iter().any(|case: &JavaCase| case.kind.is_none()) {
            Block::default()
                .with_semi(format!("String {name} = {reader}.nextString()"))
                .with_statement(names)
        } else {
            Block::default().with_semi(format!(
                "throw {json}.unknownCase({reader}, {reader}.nextString())"
            ))
        };
        let object: Block = Block::default()
            .with_semi(format!("{reader}.beginObject()"))
            .with_semi(format!("String {name} = {json}.caseName({reader})"))
            .with_statement(keys)
            .with_semi(format!("{json}.endCase({reader})"));
        self.gen_read_json_signature(file, locals)
            .with_semi(format!("{reader}.enter()"))
            .with_semi(format!("{} {value}", file.type_name()))
            .with_statement(
                IfStatement::from(format!(
                    "{reader}.peek() == {}.Token.STRING",
                    file.rt("json.JsonReader")
                ))
                .with_success_statements(text)
                .with_else_statements(object),
            )
            .with_semi(format!("{reader}.exit()"))
            .with_semi(format!("return {value}"))
    }
}
