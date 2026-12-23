use crate::python::{ModuleContext, ModuleSections, PyCode, PyExpr, PyType, PythonGenerator};
use crate::{TypeLevels, is_byte};
use proto_packet_tree::{
    GeneralType, Message, MessageField, TypeDec, TypeTag, WithFieldName, WithTypeTag,
};

/// The plan of a field of a message.
#[derive(Debug)]
struct MessageFieldPlan<'a> {
    /// The field.
    field: &'a MessageField,

    /// The name of the attribute.
    attr: String,

    /// The code of the codec of a value, which is never split.
    codec: String,

    /// If a value is a level below the message. (see [PythonGenerator::is_nested])
    is_nested: bool,
}

impl MessageFieldPlan<'_> {
    //! Properties

    /// Gets the name of the local variable of the field. (ex: `name_`)
    fn local(&self) -> String {
        format!("{}_", self.attr)
    }

    /// Checks if a present value is in a `pp.Some`, since its type is optional.
    fn is_some(&self) -> bool {
        matches!(self.field.type_tag(), TypeTag::Option { .. })
    }

    /// Gets the tag number.
    fn tag(&self) -> u16 {
        self.field.tag_number().get()
    }
}

impl PythonGenerator {
    //! Gen Message

    /// Adds the code of the `message` to the `sections`.
    ///
    /// # Note
    /// - A message is a frozen dataclass whose fields are keywords and `None` when absent.
    /// - Its fields are encoded in the order of their tags, which its codec class writes.
    pub(crate) fn gen_message(
        &self,
        context: &ModuleContext<'_>,
        sections: &mut ModuleSections,
        message: &Message,
        type_dec: &TypeDec,
    ) {
        let class: String = self.class_name(message);
        let levels: TypeLevels = context.type_dec_levels(message);
        let mut fields: Vec<MessageFieldPlan<'_>> = message
            .fields()
            .iter()
            .map(|field: &MessageField| {
                let attr: String = self.field_attr(field, true);
                let codec: String = self.field_codec(
                    context,
                    sections,
                    class.as_str(),
                    attr.as_str(),
                    field.type_tag(),
                    levels.is_counted(),
                );
                let is_nested: bool = self.is_nested(context, levels, field.type_tag());
                MessageFieldPlan {
                    field,
                    attr,
                    codec,
                    is_nested,
                }
            })
            .collect();
        sections
            .classes
            .push(self.message_class(context, &class, &fields, type_dec));
        self.gen_message_forms(context, sections, message, type_dec);
        let descriptors: Vec<PyExpr> = fields
            .iter()
            .map(|field: &MessageFieldPlan<'_>| self.message_field(field))
            .collect();
        fields.sort_by_key(MessageFieldPlan::tag);
        sections
            .codec_classes
            .push(self.message_codec_class(&class, levels, &fields));
        let mut args: Vec<PyExpr> = vec![
            PyExpr::atom(class.as_str()),
            PyExpr::atom(format!("{class}Ref")),
        ];
        args.extend(self.codec_level_args(levels));
        sections.codecs.push((
            format!("_{class}"),
            PyExpr::call(format!("_{class}__Codec"), args),
        ));
        sections.defines.push(PyExpr::exploded_call(
            format!("_{class}.define"),
            descriptors,
        ));
    }

    /// Gets the class of the `message`, whose `fields` are in the declared order.
    fn message_class(
        &self,
        context: &ModuleContext<'_>,
        class: &str,
        fields: &[MessageFieldPlan<'_>],
        type_dec: &TypeDec,
    ) -> PyCode {
        let mut code: PyCode = PyCode::default();
        code.line("@dataclasses.dataclass(frozen=True, slots=True, kw_only=True)");
        code.block(
            format!("class {class}(pp.Message):").as_str(),
            |code: &mut PyCode| {
                self.add_type_docs(code, type_dec);
                for field in fields {
                    code.blank();
                    let annotation: PyType =
                        self.optional_native_type(context, field.field.type_tag());
                    code.annotated(field.attr.as_str(), &annotation, Some("None"));
                    self.add_member_docs(code, field.field);
                }
                code.blank();
                let unknown: PyType = PyType::subscript(
                    "tuple",
                    vec![PyType::name("pp.UnknownField"), PyType::name("...")],
                );
                code.annotated(Self::UNKNOWN_FIELDS, &unknown, Some("()"));
            },
        );
        code
    }

    /// Gets the code that creates the field descriptor of the `field`.
    fn message_field(&self, field: &MessageFieldPlan<'_>) -> PyExpr {
        let mut args: Vec<PyExpr> = vec![
            PyExpr::atom(format!("\"{}\"", field.field.field_name())),
            PyExpr::atom(format!("\"{}\"", field.attr)),
            PyExpr::atom(field.codec.as_str()),
            PyExpr::atom(format!("tag={}", field.tag())),
        ];
        if field.is_some() {
            args.push(PyExpr::atom("some=True"));
        }
        PyExpr::call("pps.Field", args)
    }

    /// Gets the codec class of the message with the `class`, the `levels` and the `fields`.
    ///
    /// # Note
    /// - The `fields` are in tag order.
    fn message_codec_class(
        &self,
        class: &str,
        levels: TypeLevels,
        fields: &[MessageFieldPlan<'_>],
    ) -> PyCode {
        let mut code: PyCode = PyCode::default();
        let base: String = format!("pps.MessageCodec[{class}]");
        code.header(format!("class _{class}__Codec").as_str(), &[base], ":");
        code.indent();
        code.line("__slots__ = ()");
        code.blank();
        self.decode_header(&mut code, class);
        code.indent();
        self.gen_message_decode(&mut code, class, levels, fields);
        code.dedent();
        if !fields.is_empty() {
            code.blank();
            self.encode_header(&mut code, "encode_fields", class);
            code.indent();
            self.gen_message_encode(&mut code, fields);
            code.dedent();
        }
        code.dedent();
        code
    }

    /// Adds the body of the `decode` method of the message with the `class`, `levels` and `fields`.
    fn gen_message_decode(
        &self,
        code: &mut PyCode,
        class: &str,
        levels: TypeLevels,
        fields: &[MessageFieldPlan<'_>],
    ) {
        if levels.is_counted() {
            code.line("pps.check_level(levels)");
        }
        if fields.is_empty() {
            code.line(format!(
                "return {class}(unknown_fields=pps.all_unknown(b, s, e))"
            ));
            return;
        }
        for field in fields {
            code.line(format!("{} = None", field.local()));
        }
        code.line("unknown: list[pp.UnknownField] = []");
        code.block(
            "for tag, fs, fe in pps.message_fields(b, s, e):",
            |code: &mut PyCode| {
                code.block("match tag:", |code: &mut PyCode| {
                    for field in fields {
                        code.block(
                            format!("case {}:", field.tag()).as_str(),
                            |code: &mut PyCode| {
                                let value: PyExpr = self.message_field_decode(field);
                                code.assign(field.local().as_str(), &value);
                            },
                        );
                    }
                    code.block("case _:", |code: &mut PyCode| {
                        code.line("unknown.append(pp.UnknownField(tag, b[fs:fe]))");
                    });
                });
            },
        );
        let mut args: Vec<PyExpr> = fields
            .iter()
            .map(|field: &MessageFieldPlan<'_>| {
                PyExpr::atom(format!("{}={}", field.attr, field.local()))
            })
            .collect();
        args.push(PyExpr::atom("unknown_fields=tuple(unknown)"));
        code.statement("return ", &PyExpr::exploded_call(class, args), "");
    }

    /// Gets the code that decodes the value of the `field` from `fs` to `fe`.
    fn message_field_decode(&self, field: &MessageFieldPlan<'_>) -> PyExpr {
        let value: PyExpr = match field.field.type_tag() {
            TypeTag::General(GeneralType::String) => PyExpr::call(
                "pps.to_str",
                vec![PyExpr::atom("b"), PyExpr::atom("fs"), PyExpr::atom("fe")],
            ),
            TypeTag::List { base } if is_byte(base) => PyExpr::atom("b[fs:fe]"),
            _ => PyExpr::call(
                format!("{}.decode", field.codec),
                vec![
                    PyExpr::atom("b"),
                    PyExpr::atom("fs"),
                    PyExpr::atom("fe"),
                    self.levels_arg(field.is_nested),
                ],
            ),
        };
        if field.is_some() {
            PyExpr::call("pp.Some", vec![value])
        } else {
            value
        }
    }

    /// Adds the body of the `encode_fields` method of a message with the `fields`.
    ///
    /// # Note
    /// - The tags of the fields that are present are found first, since the header holds them.
    fn gen_message_encode(&self, code: &mut PyCode, fields: &[MessageFieldPlan<'_>]) {
        code.line("tags: list[int] = []");
        for field in fields {
            code.block(
                format!("if v.{} is not None:", field.attr).as_str(),
                |code: &mut PyCode| {
                    code.line(format!("tags.append({})", field.tag()));
                },
            );
        }
        code.line("w = pps.MessageWriter(out, tags)");
        for field in fields {
            let attr: String = format!("v.{}", field.attr);
            code.block(
                format!("if {attr} is not None:").as_str(),
                |code: &mut PyCode| {
                    let value: String = if field.is_some() {
                        format!("{attr}.value")
                    } else {
                        attr.clone()
                    };
                    match field.field.type_tag() {
                        TypeTag::General(GeneralType::String) => {
                            code.line(format!("out += pps.str_bytes({value})"));
                        }
                        TypeTag::List { base } if is_byte(base) => {
                            code.line(format!("out += {value}"));
                        }
                        _ => {
                            let encode: PyExpr = PyExpr::call(
                                format!("{}.encode", field.codec),
                                vec![
                                    PyExpr::atom(value),
                                    PyExpr::atom("out"),
                                    self.levels_arg(field.is_nested),
                                ],
                            );
                            code.statement("", &encode, "");
                        }
                    }
                    code.line("w.end()");
                },
            );
        }
        code.line("w.finish()");
    }
}
