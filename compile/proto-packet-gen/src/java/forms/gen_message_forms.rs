use crate::java::{
    FieldGetters, Getter, JavaGenerator, Locals, Primitive, Rewrite, StoredField, ValueKind,
};
use crate::jvm::{CodecConstants, Form, JvmCodecs, JvmField, JvmFile, JvmNames};
use crate::{Docs, GenError};
use code_gen::WithStatements;
use code_gen::java::{
    Access, Class, Constructor, Field, Function, Interface, Modifier, Signature, SwitchCase,
    SwitchStatement, Var, WithAccess, WithAnnotations, WithComments, WithConstructors, WithFields,
    WithFunctions, WithImplements, WithModifiers, WithResult, WithVarParams,
};
use proto_packet_tree::{Message, MessageField, ModPath, TypeDec};

impl JavaGenerator {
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
        let fields: Vec<StoredField<'_>> = self
            .message_fields(file.context(), mod_path, message)?
            .into_iter()
            .zip(message.fields())
            .map(
                |(field, schema_field): (JvmField<'_>, &MessageField)| StoredField {
                    field,
                    docs: Docs::of_member(schema_field),
                },
            )
            .collect();
        let code: String = match form {
            Form::View => {
                let mut getters: Vec<Getter> = fields
                    .iter()
                    .flat_map(|field: &StoredField| {
                        self.field_getters(file, field, true).into_vec()
                    })
                    .collect();
                getters.push(self.unknown_fields_getter(file));
                let interface: Interface = self
                    .gen_view_interface(file, "MessageView", &native, &getters)
                    .with_function(self.gen_get_field(file, &fields));
                self.form_code(file, interface, type_dec, &self.view_summary(&native))
            }
            Form::Ref => {
                let locals: Locals = Locals::new(file);
                let constants: CodecConstants = CodecConstants::default();
                let viewers: CodecConstants = CodecConstants::with_suffix(Self::VIEWER_FIELD);
                let mut getters: Vec<Getter> = self.message_ref_getters(file, &viewers, &fields);
                getters.push(self.unknown_fields_getter(file).with_semi(format!(
                    "return {}.unknownFields(this.bytes, this.start, this.end, TAG_NUMBERS)",
                    file.rt("codec.Messages")
                )));
                getters.push(self.tag_number_ref_getter(file, type_dec));
                let validate: Function =
                    self.gen_message_validate(file, &locals, &constants, &fields);
                let mut class: Class =
                    self.gen_ref_class(file, type_dec, &constants, &viewers, &getters, validate);
                class.add_field(self.gen_tag_numbers(&fields));
                let summary: Vec<String> = vec![format!(
                    " A ref of a {{@link {native}}}: a view of its checked bytes, which finds a \
                     field when it is used."
                )];
                self.form_code(file, class, type_dec, &summary)
            }
            Form::Buf => {
                let encoders: CodecConstants = CodecConstants::with_suffix("ENCODER");
                let mut getters: Vec<Getter> = fields
                    .iter()
                    .flat_map(|field: &StoredField| {
                        self.field_getters(file, field, false).into_vec()
                    })
                    .collect();
                getters.push(self.unknown_fields_getter(file));
                getters.push(self.tag_number_getter(file));
                let mut class: Class = self.gen_buf_class(file, type_dec, &getters);
                class.add_implements(format!("{}<{native}>", file.rt("MutableMessage")));
                for field in &fields {
                    for function in self.gen_message_setters(file, &encoders, field) {
                        class.add_function(function);
                    }
                    let rewrite: Rewrite = self.message_rewrite(file, field);
                    for function in self.gen_element_setters(file, field, Some(&rewrite)) {
                        class.add_function(function);
                    }
                }
                class.add_function(self.gen_buf_drop_field(file));
                class.add_function(self.gen_drop_unknown_fields(
                    format!(
                        "this.bytes = {}.dropUnknownFields(this.bytes, TAG_NUMBERS)",
                        file.rt("codec.Messages")
                    ),
                    true,
                ));
                self.add_buf_functions(file, type_dec, &mut class);
                class.add_field(self.gen_tag_numbers(&fields));
                for constant in self.gen_codec_constants(&encoders) {
                    class.add_field(constant);
                }
                let summary: Vec<String> = vec![format!(
                    " A buf of a {{@link {native}}}: its bytes, which its setters rewrite."
                )];
                self.form_code(file, class, type_dec, &summary)
            }
            Form::Builder => {
                let class: Class = self.gen_message_builder(file, type_dec, &fields);
                let summary: Vec<String> = vec![format!(
                    " A builder of a {{@link {native}}}, which encodes its fields without creating \
                     the message."
                )];
                self.form_code(file, class, type_dec, &summary)
            }
            Form::Mut | Form::ViewMut => unreachable!("a message has no mut"),
        };
        Ok(code)
    }

    /// Gets the getter of the unknown fields of a message, without its code.
    fn unknown_fields_getter(&self, file: &JvmFile<'_>) -> Getter {
        let unknown_type: String = self.unknown_fields_type(file);
        Getter::new(Self::UNKNOWN_FIELDS, unknown_type.clone(), unknown_type)
            .with_comment(" Gets the fields the message doesn't know, which it writes back.")
            .with_comment("")
            .with_comment(" @return the immutable fields, in the order of their tag numbers")
    }

    /// Generates the constant of the tag numbers of the `fields`, in order.
    pub(crate) fn gen_tag_numbers<'a, I>(&self, fields: I) -> Field
    where
        I: IntoIterator<Item = &'a StoredField<'a>>,
    {
        let mut tags: Vec<u16> = fields
            .into_iter()
            .map(|field: &StoredField| field.field.tag_number.expect("a message field"))
            .collect();
        tags.sort_unstable();
        let tags: Vec<String> = tags.iter().map(u16::to_string).collect();
        Field::from(("TAG_NUMBERS", "int[]"))
            .with_access(Access::Private)
            .with_modifier(Modifier::Static)
            .with_modifier(Modifier::Final)
            .with_initializer(format!("{{{}}}", tags.join(", ")))
    }
}

impl JavaGenerator {
    //! Message Getters

    /// Gets the getters of a ref of a message, which find the fields in its bytes.
    fn message_ref_getters(
        &self,
        file: &JvmFile<'_>,
        viewers: &CodecConstants,
        fields: &[StoredField],
    ) -> Vec<Getter> {
        let read: String = file.rt("codec.Read");
        let optional: String = file.util("Optional");
        let range: String = file.local("range");
        let mut getters: Vec<Getter> = Vec::default();
        for field in fields {
            let hint: String = self.field_hint(field);
            let tag_number: u16 = field.field.tag_number.expect("a message field");
            let find: String = format!(
                "{}.find(this.bytes, this.start, this.end, {tag_number})",
                file.rt("codec.Messages")
            );
            let pre: String = format!("long {range} = {find}");
            let start: String = format!("{read}.rangeStart({range})");
            let end: String = format!("{read}.rangeEnd({range})");
            let value: String = self.ref_value(
                file,
                viewers,
                hint.as_str(),
                field.field.type_tag,
                ["this.bytes", start.as_str(), end.as_str()],
            );
            let FieldGetters {
                getter,
                has,
                or_default,
                raw,
            } = self.field_getters(file, field, false);
            getters.push(getter.with_semi(pre.as_str()).with_semi(format!(
                "return {range} < 0 ? {optional}.empty() : {optional}.of({value})"
            )));
            if let Some(has) = has {
                getters.push(has.with_semi(format!("return {find} >= 0")));
            }
            for getter in [or_default, raw].into_iter().flatten() {
                let primitive: Primitive = field.primitive().expect("a number is a primitive");
                let stored: String = self.view_read(file, primitive, "this.bytes", start.as_str());
                getters.push(getter.with_semi(pre.as_str()).with_semi(format!(
                    "return {range} < 0 ? {} : {stored}",
                    primitive.zero()
                )));
            }
        }
        getters
    }
}

impl JavaGenerator {
    //! Message Getters by Tag Number

    /// Generates the function of a view that gets the value of a field by its tag number.
    fn gen_get_field(&self, file: &JvmFile<'_>, fields: &[StoredField]) -> Function {
        let tag_number: String = file.local("tagNumber");
        let unknown: String = format!(
            "{}.unknownField(this.{}(), {tag_number})",
            file.rt("codec.Messages"),
            Self::UNKNOWN_FIELDS
        );
        let function: Function = Function::from(
            Signature::from(Self::GET_FIELD)
                .with_result("Object")
                .with_param(Var::from((tag_number.as_str(), "int"))),
        )
        .with_modifier(Modifier::Default)
        .with_annotation("Override");
        if fields.is_empty() {
            return function.with_semi(format!("return {unknown}"));
        }
        let mut switch: SwitchStatement =
            SwitchStatement::from(tag_number.as_str()).with_return(true);
        for field in fields {
            let tag_number: u16 = field.field.tag_number.expect("a message field");
            switch.add_switch_case(
                SwitchCase::from(tag_number.to_string())
                    .with_expression(format!("{}().orElse(null)", field.stored("this"))),
            );
        }
        switch.add_switch_case(SwitchCase::default().with_expression(unknown));
        function.with_statement(switch)
    }

    /// Gets the getter of a field of a message by its tag number, without its code.
    fn tag_number_getter(&self, file: &JvmFile<'_>) -> Getter {
        Getter::new(Self::GET_FIELD, "Object".to_string(), "Object".to_string())
            .with_param(file.local("tagNumber"))
    }

    /// Gets the getter of a ref of a message that gets a field by its tag number.
    ///
    /// # Note
    /// - An unknown field is found in the bytes, and the view interface gets any other field.
    fn tag_number_ref_getter(&self, file: &JvmFile<'_>, type_dec: &TypeDec) -> Getter {
        let tag_number: String = file.local("tagNumber");
        self.tag_number_getter(file).with_semi(format!(
            "return {}.binarySearch(TAG_NUMBERS, {tag_number}) < 0 \
             ? {}.fieldBytes(this.bytes, this.start, this.end, {tag_number}) \
             : {}.super.{}({tag_number})",
            file.util("Arrays"),
            file.rt("codec.Messages"),
            self.form_name(file, type_dec, Form::View),
            Self::GET_FIELD
        ))
    }
}

impl JavaGenerator {
    //! Message Setters

    /// Generates the setter and the clear function of the `field` of a buf of a message.
    ///
    /// # Note
    /// - A present field of the same size is set in place, and any other change rewrites the bytes.
    fn gen_message_setters(
        &self,
        file: &JvmFile<'_>,
        encoders: &CodecConstants,
        field: &StoredField,
    ) -> Vec<Function> {
        let messages: String = file.rt("codec.Messages");
        let java_field: &JvmField<'_> = &field.field;
        let name: &str = java_field.name.as_str();
        let writer: String = Locals::new(file).writer_beside(name);
        let writer: &str = writer.as_str();
        let tag_number: u16 = java_field.tag_number.expect("a message field");
        let hint: String = self.field_hint(field);
        let kind: ValueKind = self.builder_kind(file, encoders, hint.as_str(), java_field.type_tag);
        let stored: String = match &kind {
            ValueKind::Primitive(primitive) => primitive.to_stored(file, name),
            _ => name.to_string(),
        };
        let param_type: String = self.builder_param_type(file, java_field.type_tag);
        let is_deprecated: bool = field.docs.is_deprecated();
        let mut setter: Function = self.gen_setter_signature(
            java_field.function("set").as_str(),
            name,
            param_type.as_str(),
        );
        setter.add_comment(format!(" Sets {}.", self.doc_name(field)));
        setter.add_comment("");
        setter.add_comment(format!(" @param {name} the value"));
        let setter: Function = setter
            .with_semi(self.new_writer(file, writer))
            .with_semi(format!("{writer}.enter()"))
            .with_semi(self.encode_value(&kind, stored.as_str(), writer))
            .with_semi(format!(
                "this.bytes = {messages}.setField(this.bytes, {tag_number}, {writer})"
            ));
        let mut clear: Function = Function::from(code_gen::java::Signature::from(
            java_field.function("clear"),
        ))
        .with_access(Access::Public);
        clear.add_comment(format!(" Clears {}.", self.doc_name(field)));
        let clear: Function = clear.with_semi(format!(
            "this.bytes = {messages}.setField(this.bytes, {tag_number}, null)"
        ));
        vec![
            self.deprecate_if(setter, is_deprecated),
            self.deprecate_if(clear, is_deprecated),
        ]
    }

    /// Generates the function of a buf that drops a field by its tag number.
    fn gen_buf_drop_field(&self, file: &JvmFile<'_>) -> Function {
        let tag_number: String = file.local("tagNumber");
        let is_present: String = file.local("isPresent");
        let messages: String = file.rt("codec.Messages");
        self.gen_drop_field_signature(file, true)
            .with_semi(format!(
                "boolean {is_present} = \
                 {messages}.find(this.bytes, 0, this.bytes.length, {tag_number}) >= 0"
            ))
            .with_semi(format!(
                "this.bytes = {messages}.setField(this.bytes, {tag_number}, null)"
            ))
            .with_semi(format!("return {is_present}"))
    }

    /// Gets how a buf of a message writes the `field` again with one element changed.
    fn message_rewrite(&self, file: &JvmFile<'_>, field: &StoredField) -> Rewrite {
        let messages: String = file.rt("codec.Messages");
        let writer: String = Locals::new(file).writer;
        let tag_number: u16 = field.field.tag_number.expect("a message field");
        Rewrite {
            range: format!("{messages}.find(this.bytes, 0, this.bytes.length, {tag_number})"),
            set: vec![format!(
                "this.bytes = {messages}.setField(this.bytes, {tag_number}, {writer})"
            )],
        }
    }
}

impl JavaGenerator {
    //! Message Builders

    /// Generates the class of the builder of a message.
    fn gen_message_builder(
        &self,
        file: &JvmFile<'_>,
        type_dec: &TypeDec,
        fields: &[StoredField],
    ) -> Class {
        let locals: Locals = Locals::new(file);
        let name: &str = file.type_name();
        let native: String = self.native_name(file, type_dec);
        let encoders: CodecConstants = CodecConstants::with_suffix("ENCODER");
        let unknown: String = file.local(Self::UNKNOWN_FIELDS);
        let pairs: Vec<(StoredField<'_>, ValueKind)> = fields
            .iter()
            .map(|field: &StoredField| {
                let hint: String = self.field_hint(field);
                let kind: ValueKind =
                    self.builder_kind(file, &encoders, hint.as_str(), field.field.type_tag);
                let stored: StoredField<'_> = StoredField {
                    field: field.field.clone(),
                    docs: field.docs.clone(),
                };
                (stored, kind)
            })
            .collect();
        let mut class: Class = Class::from(name)
            .with_access(Access::Public)
            .with_modifier(Modifier::Final)
            .with_implements(format!("{}<{native}>", file.rt("Source")));
        class.add_field(self.gen_tag_numbers(fields));
        for (field, _) in &pairs {
            for java_field in self.gen_builder_stored_fields(file, field) {
                class.add_field(java_field);
            }
        }
        class.add_field(
            Field::from((
                Self::UNKNOWN_FIELDS,
                self.unknown_fields_type(file).as_str(),
            ))
            .with_access(Access::Private)
            .with_initializer(format!("{}.of()", file.util("List"))),
        );
        class.add_constructor(
            Constructor::from(name)
                .with_access(Access::Public)
                .with_comment(" Creates a builder with every field absent."),
        );
        class.add_constructor(
            Constructor::from(name)
                .with_access(Access::Public)
                .with_comment(" Creates a builder with the fields the message doesn't know, which it writes back.")
                .with_comment("")
                .with_comment(format!(" @param {unknown} the unknown fields"))
                .with_comment(
                    " @throws IllegalArgumentException if two fields have the same tag number, \
                     or a field has a tag number the message knows",
                )
                .with_param(Var::from((
                    unknown.as_str(),
                    format!(
                        "{}<{}>",
                        file.util("Collection"),
                        file.rt("types.UnknownField")
                    )
                    .as_str(),
                )))
                .with_semi(format!(
                    "this.{} = {}.copyUnknownFields({unknown}, TAG_NUMBERS)",
                    Self::UNKNOWN_FIELDS,
                    file.rt("codec.Messages")
                )),
        );
        for (field, _) in &pairs {
            for function in self.gen_builder_field_functions(file, field) {
                class.add_function(function);
            }
        }
        class.add_function(self.gen_message_encode(file, &locals, &pairs));
        class.add_function(self.gen_builder_encode(file));
        for constant in self.gen_codec_constants(&encoders) {
            class.add_field(constant);
        }
        class
    }
}
