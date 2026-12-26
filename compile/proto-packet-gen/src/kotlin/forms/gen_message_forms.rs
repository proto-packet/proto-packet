use crate::jvm::{CodecConstants, Form, JvmCodecs, JvmField, JvmFile, JvmNames};
use crate::kotlin::{FormNames, Getter, KotlinGenerator, Locals, Rewrite, StoredField};
use crate::{Docs, GenError};
use code_gen::kotlin::{
    Access, Class, Function, IfStatement, Interface, Modifier, Object, Property, Signature, Var,
    VarInit, WhenCase, WhenStatement, WithAccess, WithComments, WithCompanion, WithExpression,
    WithFunctions, WithModifiers, WithProperties, WithSupertypes,
};
use code_gen::{Block, WithStatements};
use proto_packet_tree::{Message, MessageField, ModPath, TypeDec};

/// The name of the constant of the tag numbers of the fields of a message.
const TAG_NUMBERS: &str = "TAG_NUMBERS";

impl KotlinGenerator {
    //! Message Forms

    /// Generates the code of the `form` of the `message`.
    pub(crate) fn gen_message_form(
        &self,
        file: &JvmFile<'_>,
        mod_path: &ModPath,
        type_dec: &TypeDec,
        message: &Message,
        form: Form,
    ) -> Result<String, GenError> {
        let native: String = self.native_name(file, type_dec);
        let constants: CodecConstants = CodecConstants::default();
        let viewers: CodecConstants = CodecConstants::with_suffix(Self::VIEWER_FIELD);
        let encoders: CodecConstants = CodecConstants::with_suffix("ENCODER");
        let kotlin_fields: Vec<JvmField<'_>> =
            self.message_fields(file.context(), mod_path, message)?;
        let fields: Vec<StoredField<'_>> = kotlin_fields
            .into_iter()
            .zip(message.fields())
            .map(|(field, schema_field): (JvmField, &MessageField)| {
                let hint: String = self.field_hint(field.name.as_str());
                StoredField {
                    kind: self.form_kind(file, &encoders, hint.as_str(), field.type_tag, form),
                    field,
                    docs: Docs::of_member(schema_field),
                }
            })
            .collect();
        let names: FormNames =
            FormNames::new(self, fields.iter().map(|field: &StoredField| field.name()));
        let getters: Vec<Getter> = self.message_getters(file, &viewers, &names, &fields, form);
        let has_deprecated: bool = self.has_deprecated(&getters);
        let code: String = match form {
            Form::View => {
                let interface: Interface = self
                    .gen_view_interface(file, "MessageView", &native, &getters)
                    .with_function(self.gen_get_field(file, &fields));
                self.form_code(
                    file,
                    interface,
                    type_dec,
                    &self.view_summary(&native),
                    has_deprecated,
                )
            }
            Form::Ref => {
                let locals: Locals = Locals::new(file);
                let validate: Function =
                    self.gen_message_validate(file, &locals, &constants, &fields);
                let (mut class, mut companion): (Class, Object) = self.gen_range_class(
                    file,
                    type_dec,
                    &names,
                    &getters,
                    &[&constants, &viewers],
                    Some(validate),
                );
                companion.add_property(self.gen_tag_numbers(file, &fields));
                class.set_companion(companion);
                let summary: Vec<String> = vec![format!(
                    " A ref of a [{native}]: a view of its checked bytes, which finds a field when \
                     it is used."
                )];
                self.form_code(file, class, type_dec, &summary, has_deprecated)
            }
            Form::Buf => {
                let (mut class, mut companion): (Class, Object) =
                    self.gen_buf_class(file, type_dec, &names, &getters);
                class.add_supertype(format!("{}<{native}>", file.rt("MutableMessage")));
                for field in &fields {
                    class.add_function(self.gen_message_setter(file, &names, field));
                    let rewrite: Rewrite = self.message_rewrite(file, &names, field);
                    for function in self.gen_element_setters(file, field, &rewrite) {
                        class.add_function(function);
                    }
                }
                class.add_function(self.gen_buf_drop_field(file, &names));
                class.add_function(self.gen_buf_drop_unknown_fields(file, &names));
                self.add_buf_functions(file, type_dec, &names, &mut class);
                companion.add_property(self.gen_tag_numbers(file, &fields));
                for property in self.gen_codec_constants(&encoders) {
                    companion.add_property(property);
                }
                class.set_companion(companion);
                let summary: Vec<String> = vec![
                    format!(" A buf of a [{native}]: its bytes, which its setters rewrite."),
                    "".to_string(),
                    " A setter writes a present field of a fixed size in place, and moves the other \
                     fields otherwise."
                        .to_string(),
                ];
                self.form_code(file, class, type_dec, &summary, has_deprecated)
            }
            Form::Mut | Form::ViewMut => unreachable!("a message has no mut"),
            Form::Builder => {
                let class: Class = self.gen_message_builder(file, type_dec, &encoders, &fields);
                let summary: Vec<String> = vec![format!(
                    " A builder of a [{native}], which encodes its fields without creating the \
                     message."
                )];
                self.form_code(file, class, type_dec, &summary, has_deprecated)
            }
        };
        Ok(code)
    }

    /// Generates the constant of the sorted tag numbers of the `fields`.
    fn gen_tag_numbers(&self, file: &JvmFile<'_>, fields: &[StoredField]) -> Property {
        let mut tag_numbers: Vec<u16> = fields
            .iter()
            .map(|field: &StoredField| field.field.tag_number.expect("a message field"))
            .collect();
        tag_numbers.sort_unstable();
        let tag_numbers: Vec<String> = tag_numbers.iter().map(u16::to_string).collect();
        Property::from(Var::from((TAG_NUMBERS, file.kt("IntArray"))))
            .with_access(Access::Private)
            .with_initializer(format!("intArrayOf({})", tag_numbers.join(", ")))
    }
}

impl KotlinGenerator {
    //! Message Getters

    /// Gets the getters of the `fields` and the unknown fields of a message, for the `form`.
    fn message_getters(
        &self,
        file: &JvmFile<'_>,
        viewers: &CodecConstants,
        names: &FormNames,
        fields: &[StoredField],
        form: Form,
    ) -> Vec<Getter> {
        let [bytes, start, end]: [&str; 3] = [
            names.bytes.as_str(),
            names.start.as_str(),
            names.end.as_str(),
        ];
        let mut getters: Vec<Getter> = fields
            .iter()
            .map(|field: &StoredField| {
                Getter::new(
                    field.name(),
                    self.field_comments(field),
                    field.docs.is_deprecated(),
                )
                .with_types(self, file, form, field.type_tag(), "?")
                .with_value(form, || {
                    let read: String = file.rt("codec.Read");
                    let hint: String = self.field_hint(field.name());
                    let tag_number: u16 = field.field.tag_number.expect("a message field");
                    let value_start: String = format!("{read}.rangeStart(it)");
                    let value_end: String = format!("{read}.rangeEnd(it)");
                    let value: String = self.ref_value(
                        file,
                        viewers,
                        hint.as_str(),
                        field.type_tag(),
                        [bytes, value_start.as_str(), value_end.as_str()],
                    );
                    format!(
                        "{}.find({bytes}, {start}, {end}, {tag_number}).let {{ if (it < 0) null \
                             else {value} }}",
                        file.rt("codec.Messages")
                    )
                })
            })
            .collect();
        let comments: Vec<String> = vec![
            " The fields the message doesn't know, which it writes back.".to_string(),
            "".to_string(),
            " They are in the order of their tag numbers.".to_string(),
        ];
        let mut unknown: Getter = Getter::new(Self::UNKNOWN_FIELDS, comments, false);
        if form != Form::Builder {
            unknown = unknown.with_type(self.unknown_fields_type(file));
        }
        getters.push(unknown.with_value(form, || {
            format!(
                "{}.unknownFields({bytes}, {start}, {end}, {TAG_NUMBERS})",
                file.rt("codec.Messages")
            )
        }));
        if matches!(form, Form::Ref | Form::Buf) {
            getters.push(self.tag_number_getter(file, names, form));
        }
        getters
    }
}

impl KotlinGenerator {
    //! Message Getters by Tag Number

    /// Generates the function of a view that gets the value of a field by its tag number.
    fn gen_get_field(&self, file: &JvmFile<'_>, fields: &[StoredField]) -> Function {
        let tag_number: String = Locals::new(file).tag_number;
        let unknown: String = format!(
            "{}.unknownField(this.{}, {tag_number})",
            file.rt("codec.Messages"),
            Self::UNKNOWN_FIELDS
        );
        let function: Function = self.gen_override(
            Self::GET_FIELD,
            vec![Var::from((tag_number.as_str(), file.kt("Int")))],
            format!("{}?", file.kt("Any")),
        );
        if fields.is_empty() {
            return function.with_expression(unknown);
        }
        let mut when: WhenStatement = WhenStatement::from(tag_number).with_return();
        for field in fields {
            let tag_number: u16 = field.field.tag_number.expect("a message field");
            when.add_when_case(
                WhenCase::from(tag_number.to_string()).with_expression(field.stored("this")),
            );
        }
        when.add_when_case(WhenCase::from("else").with_expression(unknown));
        function.with_statement(when)
    }

    /// Gets the getter of a field of a message by its tag number, for a ref or a buf.
    ///
    /// # Note
    /// - A ref finds an unknown field in the bytes, and its view gets any other field.
    fn tag_number_getter(&self, file: &JvmFile<'_>, names: &FormNames, form: Form) -> Getter {
        let tag_number: String = Locals::new(file).tag_number;
        Getter::new(Self::GET_FIELD, Vec::default(), false)
            .with_function()
            .with_param(tag_number.clone())
            .with_type(format!("{}?", file.kt("Any")))
            .with_value(form, || {
                format!(
                    "if ({tag_number} in {TAG_NUMBERS}) super.{}({tag_number}) \
                     else {}.fieldBytes({}, {}, {}, {tag_number})",
                    Self::GET_FIELD,
                    file.rt("codec.Messages"),
                    names.bytes,
                    names.start,
                    names.end
                )
            })
    }
}

impl KotlinGenerator {
    //! Message Setters

    /// The doc comment of a function of a buf that drops fields.
    const BUF_DROP_COMMENT: &str = " A ref got before keeps the old bytes.";

    /// Generates the setter of the `field` of a buf, which a `null` clears.
    fn gen_message_setter(
        &self,
        file: &JvmFile<'_>,
        names: &FormNames,
        field: &StoredField,
    ) -> Function {
        let locals: Locals = Locals::new(file);
        let messages: String = file.rt("codec.Messages");
        let name: &str = field.name();
        let bytes: &str = names.bytes.as_str();
        let writer: String = self.free_name(locals.writer.as_str(), [name, bytes]);
        let tag_number: u16 = field.field.tag_number.expect("a message field");
        let set = |value: &str| -> String {
            format!("{bytes} = {messages}.setField({bytes}, {tag_number}, {value})")
        };
        let param_type: String = format!("{}?", self.builder_type(file, field.type_tag()));
        let mut function: Function = self
            .gen_setter_signature(self.setter_name(name).as_str(), name, param_type.as_str())
            .with_comment(format!(" Sets the `{name}` field."))
            .with_comment("")
            .with_comment(" A `null` clears it.")
            .with_statement(
                IfStatement::from(format!("{name} == null"))
                    .with_success_statements(Block::default().with_literal(set("null")))
                    .with_else_statements(
                        Block::default()
                            .with_statement(self.new_writer(file, writer.as_str()))
                            .with_literal(format!("{writer}.enter()"))
                            .with_literal(self.encode_value(&field.kind, name, writer.as_str()))
                            .with_literal(set(writer.as_str())),
                    ),
            );
        if field.docs.is_deprecated() {
            self.add_deprecated(file, &mut function);
        }
        function
    }

    /// Generates the function of a buf that drops a field by its tag number.
    fn gen_buf_drop_field(&self, file: &JvmFile<'_>, names: &FormNames) -> Function {
        let tag_number: String = Locals::new(file).tag_number;
        let is_present: String = file.local("isPresent");
        let messages: String = file.rt("codec.Messages");
        let bytes: &str = names.bytes.as_str();
        self.gen_override(
            Self::DROP_FIELD,
            vec![Var::from((tag_number.as_str(), file.kt("Int")))],
            file.kt("Boolean"),
        )
        .with_comment(format!(
            " Drops the field with the `{tag_number}`, known or not. Returns if the message had it."
        ))
        .with_comment("")
        .with_comment(Self::BUF_DROP_COMMENT)
        .with_statement(VarInit::from((
            Var::from((is_present.as_str(), file.kt("Boolean"))),
            format!("{messages}.find({bytes}, 0, {bytes}.size, {tag_number}) >= 0"),
        )))
        .with_literal(format!(
            "{bytes} = {messages}.setField({bytes}, {tag_number}, null)"
        ))
        .with_literal(format!("return {is_present}"))
    }

    /// Generates the function of a buf that drops the unknown fields.
    fn gen_buf_drop_unknown_fields(&self, file: &JvmFile<'_>, names: &FormNames) -> Function {
        let bytes: &str = names.bytes.as_str();
        Function::from(Signature::from(Self::DROP_UNKNOWN_FIELDS))
            .with_modifier(Modifier::Override)
            .with_comment(" Drops the fields the message doesn't know.")
            .with_comment("")
            .with_comment(Self::BUF_DROP_COMMENT)
            .with_literal(format!(
                "{bytes} = {}.dropUnknownFields({bytes}, {TAG_NUMBERS})",
                file.rt("codec.Messages")
            ))
    }

    /// Gets how a buf of a message writes the `field` again with one element changed.
    fn message_rewrite(
        &self,
        file: &JvmFile<'_>,
        names: &FormNames,
        field: &StoredField,
    ) -> Rewrite {
        let messages: String = file.rt("codec.Messages");
        let bytes: &str = names.bytes.as_str();
        let writer: String = Locals::new(file).writer;
        let tag_number: u16 = field.field.tag_number.expect("a message field");
        Rewrite {
            bytes: bytes.to_string(),
            range: format!("{messages}.find({bytes}, 0, {bytes}.size, {tag_number})"),
            set: vec![format!(
                "{bytes} = {messages}.setField({bytes}, {tag_number}, {writer})"
            )],
        }
    }
}

impl KotlinGenerator {
    //! Message Builders

    /// Generates the class of the builder of a message.
    fn gen_message_builder(
        &self,
        file: &JvmFile<'_>,
        type_dec: &TypeDec,
        encoders: &CodecConstants,
        fields: &[StoredField],
    ) -> Class {
        let locals: Locals = Locals::new(file);
        let native: String = self.native_name(file, type_dec);
        let unknown: &str = Self::UNKNOWN_FIELDS;
        let mut class: Class = Class::from(file.type_name())
            .with_supertype(format!("{}<{native}>", file.rt("Source")));
        for field in fields {
            class.add_param(self.gen_builder_property(file, field));
        }
        class.add_plain_param(
            Var::from((
                unknown,
                format!(
                    "{}<{}>",
                    file.name("kotlin.collections.Collection"),
                    file.rt("types.UnknownField")
                ),
            ))
            .with_default_value("emptyList()"),
        );
        class.add_property(
            Property::from(Var::from((unknown, self.unknown_fields_type(file))))
                .with_comment(" The fields the message doesn't know, which it writes back.")
                .with_comment("")
                .with_comment(" They are in the order of their tag numbers.")
                .with_initializer(format!(
                    "if ({unknown}.isEmpty()) emptyList() else {}.copyUnknownFields({unknown}, \
                     {TAG_NUMBERS})",
                    file.rt("codec.Messages")
                )),
        );
        class.add_function(self.gen_message_encode(file, &locals, fields));
        class.add_function(self.gen_builder_encode(file));
        let mut companion: Object =
            Object::default().with_property(self.gen_tag_numbers(file, fields));
        for property in self.gen_codec_constants(encoders) {
            companion.add_property(property);
        }
        class.set_companion(companion);
        class
    }
}
