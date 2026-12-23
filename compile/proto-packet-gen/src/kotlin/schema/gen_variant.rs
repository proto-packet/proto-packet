use crate::jvm::{CodecConstants, Form, JvmCodecs, JvmFile, JvmNames, JvmTypes};
use crate::kotlin::{KotlinGenerator, Locals, ValueKind};
use crate::{Docs, GenError, upper_snake_case};
use code_gen::kotlin::{
    Access, Class, Constructor, Function, IfStatement, Interface, Modifier, Object, Property,
    Signature, SignatureDec, Var, VarInit, WhenCase, WhenStatement, WithAccess, WithComments,
    WithCompanion, WithExpression, WithFunctions, WithModifiers, WithNestedTypes, WithProperties,
    WithResult, WithSupertypes, WithVarParams,
};
use code_gen::{Block, WithStatements};
use proto_packet_tree::{
    ModPath, TypeDec, TypeTag, Variant, VariantCase, WithCaseName, WithDeprecated,
};

/// A case of a variant, with its names in Kotlin.
struct KotlinCase<'a> {
    /// The case.
    case: &'a VariantCase,

    /// The name of its class.
    name: String,

    /// The value, if the case has one.
    value: Option<CaseValue<'a>>,
}

/// The value of a case of a variant.
struct CaseValue<'a> {
    /// The type of a value, which is the base type of an optional value.
    type_tag: &'a TypeTag,

    /// Whether the value is optional, and so nullable.
    is_optional: bool,

    /// The kind of the value, which is optional if the value is.
    kind: ValueKind,

    /// The type of the whole value, which is optional if the value is.
    full_type: &'a TypeTag,
}

impl KotlinCase<'_> {
    //! Properties

    /// Gets the tag number.
    fn tag_number(&self) -> u16 {
        self.case.tag_number().get()
    }

    /// Gets the name in the schema, which JSON uses.
    fn schema_name(&self) -> &str {
        self.case.case_name().value()
    }

    /// Checks if the primary constructor of the class takes the stored value and a marker.
    fn has_marker(&self, generator: &KotlinGenerator) -> bool {
        self.value
            .as_ref()
            .is_some_and(|value: &CaseValue| generator.is_converted(value.type_tag))
    }
}

impl KotlinGenerator {
    //! Variant

    /// Generates the sealed interface of the `variant`, with a class for each case.
    pub(crate) fn gen_variant(
        &self,
        file: &JvmFile<'_>,
        mod_path: &ModPath,
        type_dec: &TypeDec,
        variant: &Variant,
    ) -> Result<Interface, GenError> {
        let locals: Locals = Locals::new(file);
        let constants: CodecConstants = CodecConstants::default();
        let names: Vec<String> = self.variant_case_names(mod_path, type_dec, variant.cases())?;
        let cases: Vec<KotlinCase<'_>> = variant
            .cases()
            .iter()
            .zip(names)
            .map(|(case, name): (&VariantCase, String)| {
                let hint: String = upper_snake_case(name.trim_end_matches('_'));
                let value: Option<CaseValue<'_>> = case.type_tag().map(|type_tag: &TypeTag| {
                    let kind: ValueKind = match self.value_kind(file, &constants, &hint, type_tag) {
                        ValueKind::Codec(codec) => {
                            ValueKind::Codec(self.in_codecs(&constants, codec))
                        }
                        kind => kind,
                    };
                    let (base, is_optional): (&TypeTag, bool) = match type_tag {
                        TypeTag::Option { base } => (base.as_ref(), true),
                        _ => (type_tag, false),
                    };
                    CaseValue {
                        type_tag: base,
                        is_optional,
                        kind,
                        full_type: type_tag,
                    }
                });
                KotlinCase { case, name, value }
            })
            .collect();

        let name: &str = file.type_name();
        let mut interface: Interface = Interface::from(name)
            .with_modifier(Modifier::Sealed)
            .with_supertype(file.rt("Packet"))
            .with_supertype(format!("{}<{name}>", file.kt("Comparable")))
            .with_supertype(self.form_name(file, type_dec, Form::View));
        interface.add_signature_dec(
            SignatureDec::from(Signature::from("tagNumber").with_result(file.kt("Int")))
                .with_comment(" Gets the tag number of the case.")
                .with_modifier(Modifier::Override),
        );
        for function in self.gen_variant_view_functions(file, mod_path, type_dec, variant)? {
            interface.add_function(function);
        }
        interface.add_function(self.gen_compare_encoded(file, &locals));
        for case in &cases {
            interface.add_nested_type(self.gen_case_class(file, &locals, &constants, case));
        }
        interface.add_nested_type(self.gen_unrecognized_case(file, &locals, &cases));
        let codec_properties: Vec<Property> = self.gen_codec_constants(&constants);
        if !codec_properties.is_empty() {
            let mut codecs: Object = Object::from(Self::CODECS)
                .with_access(Access::Private)
                .with_comment(" The codecs of the values of the cases.");
            for property in codec_properties {
                codecs.add_property(property.with_access(Access::Public));
            }
            interface.add_nested_type(codecs);
        }

        let companion: Object = Object::default()
            .with_property(self.gen_codec_property(
                file,
                file.rt("codec.Codec").as_str(),
                format!(
                    "{}.variant(::decode, {}, ::readJson)",
                    file.rt("codec.Named"),
                    self.validator(file, type_dec)
                ),
            ))
            .with_function(self.gen_decode_all(file, &locals))
            .with_function(self.gen_variant_decode(file, &locals, &cases))
            .with_function(self.gen_from_json(file, &locals))
            .with_function(self.gen_variant_read_json(file, &locals, &cases));
        interface.set_companion(companion);
        let has_deprecated: bool = variant.cases().iter().any(VariantCase::is_deprecated);
        self.add_type_docs(file, &mut interface, type_dec, has_deprecated);
        Ok(interface)
    }

    /// Gets the `codec` of a value, in the object of the codecs if it is one of the `constants`.
    fn in_codecs(&self, constants: &CodecConstants, codec: String) -> String {
        if constants.contains(codec.as_str()) {
            format!("{}.{codec}", Self::CODECS)
        } else {
            codec
        }
    }

    /// Gets the expression of the `value` of a case as the type of its codec.
    ///
    /// # Note
    /// - An optional value is nullable, and its codec takes an `Optional`.
    fn codec_case_value(&self, file: &JvmFile<'_>, value: &CaseValue, expression: &str) -> String {
        if value.is_optional {
            format!("{}.ofNullable({expression})", file.util("Optional"))
        } else {
            expression.to_string()
        }
    }

    /// Gets the expression of the value of a case of the `expression` of the type of its codec.
    fn stored_case_value(&self, value: &CaseValue, expression: String) -> String {
        if value.is_optional {
            format!("{expression}.orElse(null)")
        } else {
            expression
        }
    }
}

impl KotlinGenerator {
    //! Variant: Cases

    /// Generates the class of the `case`, or the object of a case without a value.
    fn gen_case_class(
        &self,
        file: &JvmFile<'_>,
        locals: &Locals,
        constants: &CodecConstants,
        case: &KotlinCase,
    ) -> code_gen::kotlin::NestedType {
        let writer: &str = locals.writer.as_str();
        let tag_number: u16 = case.tag_number();
        let mut encode: Function = self
            .gen_encode_signature(file, locals)
            .with_literal(format!("{writer}.enter()"))
            .with_literal(format!("{writer}.writeShort({tag_number})"));
        let mut write_json: Function = self.gen_write_json_signature(file, locals);
        let tag_number_function: Function = self
            .gen_override("tagNumber", vec![], file.kt("Int"))
            .with_expression(tag_number.to_string());
        let Some(value) = &case.value else {
            write_json.add_literal(format!("{writer}.value(\"{}\")", case.schema_name()));
            let mut object: Object = Object::from(case.name.as_str())
                .with_modifier(Modifier::Data)
                .with_supertype(file.type_name())
                .with_function(tag_number_function)
                .with_function(encode.with_literal(format!("{writer}.exit()")))
                .with_function(write_json);
            let fallback: String = format!("The `{}` case.", case.schema_name());
            self.add_member_docs(file, &mut object, &Docs::of_member(case.case), &fallback);
            return object.into();
        };

        let value_name: &str = locals.value.as_str();
        let this_value: String = format!("this.{value_name}");
        let property_type: String = self.case_type(file, value, false);
        let mut class: Class = Class::from(case.name.as_str())
            .with_param(
                Property::from(Var::from((value_name, property_type.as_str())))
                    .with_comment(" The value."),
            )
            .with_supertype(file.type_name());
        let fallback: String = format!("The `{}` case.", case.schema_name());
        self.add_member_docs(file, &mut class, &Docs::of_member(case.case), &fallback);
        if case.has_marker(self) {
            class.set_constructor_access(Access::Internal);
            class.add_plain_param(Var::from(("unit", file.kt("Unit"))));
            let hint: String = format!("{}_ELEMENT", upper_snake_case(case.name.as_str()));
            let codec = |type_tag: &TypeTag| -> String {
                let codec: String = self.value_codec(file, constants, hint.as_str(), type_tag);
                self.in_codecs(constants, codec)
            };
            let stored: String = if value.is_optional {
                let stored: String = self.stored_value(file, value.type_tag, "it", codec);
                format!("{value_name}?.let {{ {stored} }}")
            } else {
                self.stored_value(file, value.type_tag, value_name, codec)
            };
            class.add_constructor(
                Constructor::default()
                    .with_comment(" Creates the case.")
                    .with_param(Var::from((value_name, self.case_type(file, value, true))))
                    .with_delegation(format!("{stored}, {}", file.kt("Unit"))),
            );
        }
        let codec_value: String = self.codec_case_value(file, value, this_value.as_str());
        encode.add_literal(self.encode_value(&value.kind, codec_value.as_str(), writer));
        write_json.add_literal(format!("{writer}.beginObject()"));
        write_json.add_literal(format!("{writer}.name(\"{}\")", case.schema_name()));
        write_json.add_literal(self.write_json_value(
            file,
            &value.kind,
            value.full_type,
            codec_value.as_str(),
            writer,
        ));
        write_json.add_literal(format!("{writer}.endObject()"));
        class.add_function(tag_number_function);
        class.add_function(encode.with_literal(format!("{writer}.exit()")));
        class.add_function(write_json);
        for function in self.gen_case_object_functions(file, locals, case, value) {
            class.add_function(function);
        }
        class.into()
    }

    /// Gets the type of the property of the `value`, or of the parameter it is created from.
    fn case_type(&self, file: &JvmFile<'_>, value: &CaseValue, is_param: bool) -> String {
        let kotlin_type: String = if is_param {
            self.param_type(file, value.type_tag)
        } else {
            self.ref_type(file, value.type_tag)
        };
        if value.is_optional {
            format!("{kotlin_type}?")
        } else {
            kotlin_type
        }
    }

    /// Generates the `equals`, `hashCode` and `toString` functions of the class of the `case`.
    fn gen_case_object_functions(
        &self,
        file: &JvmFile<'_>,
        locals: &Locals,
        case: &KotlinCase,
        value: &CaseValue,
    ) -> Vec<Function> {
        let value_name: &str = locals.value.as_str();
        let other: &str = locals.other.as_str();
        let text: &str = locals.text.as_str();
        let this_value: String = format!("this.{value_name}");
        let that_value: String = format!("{other}.{value_name}");
        let a: String = self.codec_case_value(file, value, this_value.as_str());
        let b: String = self.codec_case_value(file, value, that_value.as_str());
        let (check, hash): (String, String) =
            if value.is_optional || !self.is_equal_by_operator(&value.kind) {
                (
                    self.equal_values(file, &value.kind, a.as_str(), b.as_str()),
                    self.hash_value(&value.kind, a.as_str()),
                )
            } else {
                (
                    format!("{this_value} == {that_value}"),
                    self.hash_value(&value.kind, this_value.as_str()),
                )
            };
        let format: Block =
            Block::default().with_literal(self.format_value(file, &value.kind, a.as_str(), text));
        vec![
            self.gen_equals(file, locals, case.name.as_str(), vec![check]),
            self.gen_override("hashCode", vec![], file.kt("Int"))
                .with_expression(hash),
            self.gen_to_string(
                file,
                locals,
                case.name.as_str(),
                vec![(value_name.to_string(), format)],
            ),
        ]
    }

    /// Generates the class of the cases the variant doesn't know.
    fn gen_unrecognized_case(
        &self,
        file: &JvmFile<'_>,
        locals: &Locals,
        cases: &[KotlinCase],
    ) -> Class {
        let writer: &str = locals.writer.as_str();
        let value: &str = locals.value.as_str();
        let other: &str = locals.other.as_str();
        let tag_number: &str = locals.tag_number.as_str();
        let int: String = file.kt("Int");
        let unrecognized: &str = Self::UNRECOGNIZED;
        let known: String = cases
            .iter()
            .map(|case: &KotlinCase| format!(", {}", case.tag_number()))
            .collect();
        Class::from(unrecognized)
            .with_comment(" A case the variant doesn't know, which keeps its bytes to write back.")
            .with_comment("")
            .with_comment(
                " @throws IllegalArgumentException if the tag number is not from 1 to 65535, or \
                 is known",
            )
            .with_param(
                Property::from(Var::from((tag_number, int.as_str()))).with_access(Access::Private),
            )
            .with_param(
                Property::from(Var::from((value, file.rt("types.ByteList"))))
                    .with_comment(" The encoded value."),
            )
            .with_supertype(file.type_name())
            .with_init_block(Block::default().with_literal(format!(
                "{}.checkUnrecognized({tag_number}{known})",
                file.rt("codec.Named")
            )))
            .with_function(
                self.gen_override("tagNumber", vec![], int.clone())
                    .with_expression(format!("this.{tag_number}")),
            )
            .with_function(
                self.gen_encode_signature(file, locals)
                    .with_literal(format!("{writer}.enter()"))
                    .with_literal(format!("{writer}.writeShort(this.{tag_number})"))
                    .with_literal(format!("this.{value}.writeTo({writer})"))
                    .with_literal(format!("{writer}.exit()")),
            )
            .with_function(
                self.gen_write_json_signature(file, locals)
                    .with_literal(format!("{writer}.beginObject()"))
                    .with_literal(format!("{writer}.name(this.{tag_number}.toString())"))
                    .with_literal(format!("this.{value}.writeBase64({writer})"))
                    .with_literal(format!("{writer}.endObject()")),
            )
            .with_function(self.gen_equals(
                file,
                locals,
                unrecognized,
                vec![
                    format!("this.{tag_number} == {other}.{tag_number}"),
                    format!("this.{value} == {other}.{value}"),
                ],
            ))
            .with_function(
                self.gen_override("hashCode", vec![], int)
                    .with_expression(format!("31 * this.{tag_number} + this.{value}.hashCode()")),
            )
            .with_function(self.gen_to_string(
                file,
                locals,
                unrecognized,
                vec![
                        (
                            tag_number.to_string(),
                            Block::default()
                                .with_literal(format!("{}.append(this.{tag_number})", locals.text)),
                        ),
                        (
                            value.to_string(),
                            Block::default()
                                .with_literal(format!("{}.append(this.{value})", locals.text)),
                        ),
                    ],
            ))
    }
}

impl KotlinGenerator {
    //! Variant: Decoding

    /// Gets the expression that creates the case with a stored value of the `expression`.
    fn new_case(&self, file: &JvmFile<'_>, case: &KotlinCase, expression: String) -> String {
        if case.has_marker(self) {
            format!("{}({expression}, {})", case.name, file.kt("Unit"))
        } else {
            format!("{}({expression})", case.name)
        }
    }

    /// Generates the static `decode` function of a variant.
    fn gen_variant_decode(
        &self,
        file: &JvmFile<'_>,
        locals: &Locals,
        cases: &[KotlinCase],
    ) -> Function {
        let bytes: &str = locals.bytes.as_str();
        let end: &str = locals.end.as_str();
        let read: String = file.rt("codec.Read");
        let tag_number: &str = locals.tag_number.as_str();
        let value_start: &str = locals.value_start.as_str();
        let below: String = locals.below();
        let int: String = file.kt("Int");
        let mut when: WhenStatement = WhenStatement::from(tag_number).with_return();
        for case in cases {
            let mut when_case: WhenCase = WhenCase::from(case.tag_number().to_string());
            let created: String = match &case.value {
                Some(value) => {
                    if let Some(size) = self.checked_size(&value.kind) {
                        when_case
                            .add_literal(format!("{read}.checkSize({value_start}, {end}, {size})"));
                    }
                    let decoded: String = self.decode_value(
                        file,
                        &value.kind,
                        [bytes, value_start, end, below.as_str()],
                    );
                    self.new_case(file, case, self.stored_case_value(value, decoded))
                }
                None => {
                    when_case.add_literal(format!("{read}.checkSize({value_start}, {end}, 0)"));
                    case.name.clone()
                }
            };
            when.add_when_case(when_case.with_literal(created));
        }
        when.add_when_case(WhenCase::from("else").with_expression(format!(
            "{}({tag_number}, {}.copyOf({bytes}, {value_start}, {end}))",
            Self::UNRECOGNIZED,
            file.rt("types.ByteList")
        )));
        self.gen_decode_signature(file, locals)
            .with_literal(format!("{read}.checkLevels({})", locals.levels))
            .with_statement(VarInit::from((
                Var::from((tag_number, int.as_str())),
                format!("{read}.variantTag({bytes}, {}, {end})", locals.start),
            )))
            .with_statement(VarInit::from((
                Var::from((value_start, int.as_str())),
                format!("{} + 2", locals.start),
            )))
            .with_statement(when)
    }
}

impl KotlinGenerator {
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
        cases: &[KotlinCase],
    ) -> Function {
        let reader: &str = locals.reader.as_str();
        let value: &str = locals.value.as_str();
        let name: &str = locals.name.as_str();
        let json: String = file.rt("codec.Json");
        let tag_number: &str = locals.tag_number.as_str();
        let string: String = file.kt("String");

        let mut names: WhenStatement = WhenStatement::from(name);
        let mut keys: WhenStatement = WhenStatement::from(name);
        for case in cases {
            let label: String = format!("\"{}\"", case.schema_name());
            let tag_label: String = format!("\"{}\"", case.tag_number());
            match &case.value {
                Some(case_value) => {
                    let read: String =
                        self.read_json_value(file, &case_value.kind, case_value.full_type, reader);
                    keys.add_when_case(WhenCase::from(label).with_expression(self.new_case(
                        file,
                        case,
                        self.stored_case_value(case_value, read),
                    )));
                    let codec: String =
                        self.kind_codec(file, &case_value.kind, case_value.full_type);
                    let decoded: String = format!("{json}.decodeBytes({reader}, {codec})");
                    keys.add_when_case(WhenCase::from(tag_label).with_expression(self.new_case(
                        file,
                        case,
                        self.stored_case_value(case_value, decoded),
                    )));
                }
                None => {
                    names.add_when_case(
                        WhenCase::from(label.as_str()).with_expression(case.name.as_str()),
                    );
                    keys.add_when_case(
                        WhenCase::from(label)
                            .with_literal(format!("{reader}.nextNull()"))
                            .with_literal(case.name.as_str()),
                    );
                    keys.add_when_case(
                        WhenCase::from(tag_label)
                            .with_literal(format!("{json}.readEmptyBytes({reader})"))
                            .with_literal(case.name.as_str()),
                    );
                }
            }
        }
        names.add_when_case(
            WhenCase::from("else")
                .with_expression(format!("throw {json}.unknownCase({reader}, {name})")),
        );
        keys.add_when_case(
            WhenCase::from("else")
                .with_statement(VarInit::from((
                    Var::from((tag_number, file.kt("Int"))),
                    format!("{json}.unrecognizedTag({reader}, {name})"),
                )))
                .with_literal(format!(
                    "{}({tag_number}, {}.wrap({json}.readBase64({reader})))",
                    Self::UNRECOGNIZED,
                    file.rt("types.ByteList")
                )),
        );
        let text: Block = if cases.iter().any(|case: &KotlinCase| case.value.is_none()) {
            Block::default()
                .with_statement(VarInit::from((
                    Var::from((name, string.as_str())),
                    format!("{reader}.nextString()"),
                )))
                .with_statement(names.with_assignment(value))
        } else {
            Block::default().with_literal(format!(
                "throw {json}.unknownCase({reader}, {reader}.nextString())"
            ))
        };
        let object: Block = Block::default()
            .with_literal(format!("{reader}.beginObject()"))
            .with_statement(VarInit::from((
                Var::from((name, string.as_str())),
                format!("{json}.caseName({reader})"),
            )))
            .with_statement(keys.with_assignment(value))
            .with_literal(format!("{json}.endCase({reader})"));
        self.gen_read_json_signature(file, locals)
            .with_literal(format!("{reader}.enter()"))
            .with_statement(Property::from(Var::from((value, file.type_name()))))
            .with_statement(
                IfStatement::from(format!(
                    "{reader}.peek() == {}.Token.STRING",
                    file.rt("json.JsonReader")
                ))
                .with_success_statements(text)
                .with_else_statements(object),
            )
            .with_literal(format!("{reader}.exit()"))
            .with_literal(format!("return {value}"))
    }
}
