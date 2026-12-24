use crate::jvm::{
    CodecConstants, Form, JvmCodecs, JvmContext, JvmFile, JvmGenerator, JvmNames, JvmTypes,
};
use crate::kotlin::{KotlinGenerator, Locals, StoredField, ValueKind};
use crate::{Docs, FieldLayout, FieldPresence, GenError};
use code_gen::kotlin::{
    Access, Class, Function, Interface, Modifier, Object, Property, Signature, SignatureDec, Var,
    VarInit, WithAccess, WithAnnotations, WithComments, WithExpression, WithFunctions,
    WithModifiers, WithProperties, WithResult, WithSupertypes, WithVarParams,
};
use code_gen::{Statement, WithStatements};
use proto_packet_tree::{ModPath, TypeDec, TypeTag};

/// A field of a struct, with where it is.
pub(crate) struct LaidField<'a> {
    /// The field.
    pub(crate) stored: StoredField<'a>,

    /// Where its value is.
    pub(crate) layout: FieldLayout,

    /// How its presence is stored.
    pub(crate) presence: FieldPresence,
}

/// A getter of a view interface, with its value in a ref.
pub(crate) struct Getter {
    /// The name of the property, or of the function of a case of a variant.
    pub(crate) name: String,

    /// The type in a ref, a buf or a mut.
    pub(crate) ref_type: String,

    /// The type in the view interface.
    pub(crate) view_type: String,

    /// The doc comment in the view interface.
    pub(crate) comments: Vec<String>,

    /// Whether the field or the case it gets is deprecated.
    pub(crate) is_deprecated: bool,

    /// Whether it is a function, which a case of a variant is.
    pub(crate) is_function: bool,

    /// The name of its `Int` parameter, which only the getter of a field by its tag number has.
    pub(crate) param: Option<String>,

    /// The expression of its value in a ref.
    pub(crate) value: String,
}

impl Getter {
    //! Construction

    /// Creates the getter of a property with the `name`, without its types and its value.
    pub(crate) fn new<S>(name: S, comments: Vec<String>, is_deprecated: bool) -> Self
    where
        S: Into<String>,
    {
        Self {
            name: name.into(),
            ref_type: String::default(),
            view_type: String::default(),
            comments,
            is_deprecated,
            is_function: false,
            param: None,
            value: String::default(),
        }
    }

    /// Makes the getter a function. Returns the getter itself.
    pub(crate) fn with_function(mut self) -> Self {
        self.is_function = true;
        self
    }

    /// Sets the name of the `Int` parameter of a function. Returns the getter itself.
    pub(crate) fn with_param(mut self, param: String) -> Self {
        self.param = Some(param);
        self
    }

    /// Sets the type of the `type_tag` and the `suffix` the `form` uses. Returns the getter itself.
    ///
    /// # Note
    /// - Only the types a form uses are named, so its file imports only those.
    pub(crate) fn with_types(
        mut self,
        generator: &KotlinGenerator,
        file: &JvmFile<'_>,
        form: Form,
        type_tag: &TypeTag,
        suffix: &str,
    ) -> Self {
        match form {
            Form::View => {
                self.view_type = format!("{}{suffix}", generator.view_type(file, type_tag));
            }
            Form::Ref | Form::Buf | Form::Mut => {
                self.ref_type = format!("{}{suffix}", generator.view_ref_type(file, type_tag));
            }
            Form::Builder | Form::ViewMut => {}
        }
        self
    }

    /// Sets the type in every form that uses one to the `kotlin_type`. Returns the getter itself.
    pub(crate) fn with_type(mut self, kotlin_type: String) -> Self {
        self.ref_type = kotlin_type.clone();
        self.view_type = kotlin_type;
        self
    }

    /// Sets the value to the result of `value` if the `form` is a ref. Returns the getter itself.
    pub(crate) fn with_value<F>(mut self, form: Form, value: F) -> Self
    where
        F: FnOnce() -> String,
    {
        if form == Form::Ref {
            self.value = value();
        }
        self
    }
}

/// The names of the private properties of a form of bytes, which no property of a field has.
pub(crate) struct FormNames {
    /// The bytes.
    pub(crate) bytes: String,

    /// The start of the value.
    pub(crate) start: String,

    /// The end of the value.
    pub(crate) end: String,
}

impl FormNames {
    //! Construction

    /// Creates the names that aren't the names of the properties of the `fields`.
    pub(crate) fn new<'a, I>(generator: &KotlinGenerator, fields: I) -> Self
    where
        I: IntoIterator<Item = &'a str>,
    {
        let taken: Vec<&str> = fields.into_iter().collect();
        let name = |base: &str| -> String { generator.free_name(base, taken.iter().copied()) };
        Self {
            bytes: name("bytes_"),
            start: name("start_"),
            end: name("end_"),
        }
    }
}

impl KotlinGenerator {
    //! Files

    /// Generates the code of each form of the `type_dec`, with its file.
    pub(crate) fn gen_forms<'a>(
        &self,
        context: &'a JvmContext,
        mod_path: &ModPath,
        type_dec: &TypeDec,
    ) -> Result<Vec<(JvmFile<'a>, String)>, GenError> {
        let package: String = self.package_name(mod_path.to_ref());
        let type_name: String = self.type_name(type_dec);
        let mut files: Vec<(JvmFile<'a>, String)> = Vec::default();
        for form in Form::of(type_dec) {
            let mut file: JvmFile<'a> =
                JvmFile::new::<Self>(context, package.clone(), form.name(type_name.as_str()));
            if !matches!(form, Form::View | Form::ViewMut) {
                file.add_nested(Self::COMPANION);
            }
            let code: String = match type_dec {
                TypeDec::Struct(structure) => {
                    let checks: Vec<String> = match form {
                        Form::Ref | Form::Builder => {
                            self.gen_layout_checks(&file, mod_path, type_dec)
                        }
                        Form::Buf | Form::Mut | Form::View | Form::ViewMut => Vec::default(),
                    };
                    let code: String =
                        self.gen_struct_form(&file, mod_path, type_dec, structure, *form)?;
                    self.add_layout_checks(code, checks.as_slice())
                }
                TypeDec::Message(message) => {
                    self.gen_message_form(&file, mod_path, type_dec, message, *form)?
                }
                TypeDec::Variant(variant) => {
                    self.gen_variant_form(&file, mod_path, type_dec, variant, *form)?
                }
                TypeDec::Enum(_) | TypeDec::Service(_) => unreachable!("it has no forms"),
            };
            files.push((file, code));
        }
        Ok(files)
    }

    /// Gets the name of the native type of a form in the `file`.
    pub(crate) fn native_name(&self, file: &JvmFile<'_>, type_dec: &TypeDec) -> String {
        file.name(format!("{}.{}", file.package(), self.type_name(type_dec)).as_str())
    }

    /// Gets the name of the `form` of the type of a form in the `file`.
    pub(crate) fn form_name(&self, file: &JvmFile<'_>, type_dec: &TypeDec, form: Form) -> String {
        let name: String = form.name(self.type_name(type_dec).as_str());
        file.name(format!("{}.{name}", file.package()).as_str())
    }

    /// The kind of a value a form doesn't encode.
    pub(crate) const NO_KIND: ValueKind = ValueKind::Codec(String::new());

    /// Gets the kind of a value of the `type_tag` the `form` encodes.
    ///
    /// # Note
    /// - A view or a ref encodes no value, so it has no kinds and its file imports no encoders.
    pub(crate) fn form_kind(
        &self,
        file: &JvmFile<'_>,
        encoders: &CodecConstants,
        hint: &str,
        type_tag: &TypeTag,
        form: Form,
    ) -> ValueKind {
        match form {
            Form::View | Form::Ref | Form::ViewMut => Self::NO_KIND,
            Form::Buf | Form::Mut | Form::Builder => {
                self.builder_kind(file, encoders, hint, type_tag)
            }
        }
    }

    /// Gets the validator of the codec of the native `file`, a lambda that calls its ref.
    ///
    /// # Note
    /// - A reference to the companion of the ref would load the ref with the native type.
    /// - The ref of a type that holds itself would then see the codec of the type before it is set.
    pub(crate) fn validator(&self, file: &JvmFile<'_>, type_dec: &TypeDec) -> String {
        let locals: Locals = Locals::new(file);
        let args: String = [
            locals.bytes.as_str(),
            locals.start.as_str(),
            locals.end.as_str(),
            locals.levels.as_str(),
        ]
        .join(", ");
        format!(
            "{{ {args} -> {}.validate({args}) }}",
            self.form_name(file, type_dec, Form::Ref)
        )
    }

    /// Gets the code of the form `item` with the `summary` of its docs.
    ///
    /// # Note
    /// - The docs are added after the code names the types, so a deprecated one is known.
    /// - The form of a deprecated type is deprecated.
    /// - A form whose code names a deprecated element has the warnings suppressed.
    pub(crate) fn form_code<I>(
        &self,
        file: &JvmFile<'_>,
        mut item: I,
        type_dec: &TypeDec,
        summary: &[String],
        has_deprecated: bool,
    ) -> String
    where
        I: WithComments + WithAnnotations + Statement,
    {
        for line in summary {
            item.add_comment(line.as_str());
        }
        let is_deprecated: bool = Docs::of_type(type_dec).is_deprecated();
        if is_deprecated {
            self.add_deprecated(file, &mut item);
        }
        if is_deprecated || has_deprecated || file.uses_deprecated() {
            item.add_annotation(format!("{}(\"DEPRECATION\")", file.kt("Suppress")));
        }
        item.to_code()
    }

    /// Checks if a getter of the `getters` is deprecated.
    pub(crate) fn has_deprecated(&self, getters: &[Getter]) -> bool {
        getters.iter().any(|getter: &Getter| getter.is_deprecated)
    }
}

impl KotlinGenerator {
    //! View Interfaces

    /// Generates the view interface of the type with the `native` name, with the `getters`.
    ///
    /// # Note
    /// - It extends the runtime interface with the name `extends`. (ex: `Source`)
    pub(crate) fn gen_view_interface(
        &self,
        file: &JvmFile<'_>,
        extends: &str,
        native: &str,
        getters: &[Getter],
    ) -> Interface {
        let mut interface: Interface = Interface::from(file.type_name())
            .with_supertype(format!("{}<{native}>", file.rt(extends)));
        for getter in getters {
            if getter.is_function {
                let mut signature: SignatureDec = SignatureDec::from(
                    Signature::from(getter.name.as_str()).with_result(getter.view_type.as_str()),
                );
                for line in &getter.comments {
                    signature.add_comment(line.as_str());
                }
                if getter.is_deprecated {
                    self.add_deprecated(file, &mut signature);
                }
                interface.add_signature_dec(signature);
            } else {
                let mut property: Property =
                    Property::from(Var::from((getter.name.as_str(), getter.view_type.as_str())));
                for line in &getter.comments {
                    property.add_comment(line.as_str());
                }
                if getter.is_deprecated {
                    self.add_deprecated(file, &mut property);
                }
                interface.add_property(property);
            }
        }
        interface
    }

    /// Gets the summary of the doc comment of a view interface.
    pub(crate) fn view_summary(&self, native: &str) -> Vec<String> {
        vec![
            format!(" The getters of a [{native}], which its ref and its buf share."),
            "".to_string(),
            " A collection of a value holds its values, and of a form holds their forms."
                .to_string(),
        ]
    }
}

impl KotlinGenerator {
    //! Getters

    /// Generates the `getters` of a form, which read their values or `delegate` to a ref.
    ///
    /// # Note
    /// - A buf or a mut delegates to a ref of its bytes. (ex: `asRef().x`)
    fn gen_getters<C>(&self, file: &JvmFile<'_>, getters: &[Getter], class: &mut C, delegate: bool)
    where
        C: WithProperties + WithFunctions,
    {
        for getter in getters {
            let param: &str = getter.param.as_deref().unwrap_or_default();
            let value: String = if !delegate {
                getter.value.clone()
            } else if getter.is_function {
                format!("asRef().{}({param})", getter.name)
            } else {
                format!("asRef().{}", getter.name)
            };
            if getter.is_function {
                let mut signature: Signature =
                    Signature::from(getter.name.as_str()).with_result(getter.ref_type.as_str());
                if getter.param.is_some() {
                    signature.add_param(Var::from((param, file.kt("Int"))));
                }
                let mut function: Function = Function::from(signature)
                    .with_modifier(Modifier::Override)
                    .with_expression(value);
                if getter.is_deprecated {
                    self.add_deprecated(file, &mut function);
                }
                class.add_function(function);
            } else {
                let mut property: Property =
                    Property::from(Var::from((getter.name.as_str(), getter.ref_type.as_str())))
                        .with_modifier(Modifier::Override)
                        .with_getter(value);
                if getter.is_deprecated {
                    self.add_deprecated(file, &mut property);
                }
                class.add_property(property);
            }
        }
    }
}

impl KotlinGenerator {
    //! Refs and Muts

    /// Generates the class of a form of a range of checked bytes, with the `getters`.
    ///
    /// # Note
    /// - A ref has the getters and the `validate` function, and a mut delegates to a ref.
    pub(crate) fn gen_range_class(
        &self,
        file: &JvmFile<'_>,
        type_dec: &TypeDec,
        names: &FormNames,
        getters: &[Getter],
        constants: &[&CodecConstants],
        validate: Option<Function>,
    ) -> (Class, Object) {
        let locals: Locals = Locals::new(file);
        let name: &str = file.type_name();
        let int: String = file.kt("Int");
        let is_ref: bool = validate.is_some();
        let (form, noun): (Form, &str) = if is_ref {
            (Form::Ref, "ref")
        } else {
            (Form::Mut, "mut")
        };
        let mut class: Class = Class::from(name)
            .with_supertype(self.form_name(file, type_dec, Form::View))
            .with_param(
                Property::from(Var::from((names.bytes.as_str(), file.kt("ByteArray"))))
                    .with_access(Access::Private),
            )
            .with_param(
                Property::from(Var::from((names.start.as_str(), int.as_str())))
                    .with_access(Access::Private),
            )
            .with_param(
                Property::from(Var::from((names.end.as_str(), int.as_str())))
                    .with_access(Access::Private),
            );
        class.set_constructor_access(Access::Private);
        if !is_ref {
            class.add_function(self.gen_as_ref(file, type_dec, names, true));
        }
        self.gen_getters(file, getters, &mut class, !is_ref);

        let mut companion: Object = Object::default();
        if is_ref {
            companion.add_property(
                Property::from(Var::from((
                    "VIEWER",
                    format!("{}<{name}>", file.rt("codec.Viewer")),
                )))
                .with_comment(" Views checked bytes, for the getters of the refs that hold one.")
                .with_annotation(file.name("kotlin.jvm.JvmField"))
                .with_initializer(format!("{}(::{name})", file.rt("codec.Viewer"))),
            );
        }
        for constants in constants {
            for property in self.gen_codec_constants(constants) {
                companion.add_property(property);
            }
        }
        let bytes: &str = locals.bytes.as_str();
        let start: &str = locals.start.as_str();
        let end: &str = locals.end.as_str();
        companion.add_function(
            self.gen_static(
                file,
                Signature::from("of")
                    .with_result(name)
                    .with_param(Var::from((bytes, file.kt("ByteArray")))),
            )
            .with_comment(format!(
                " Creates a {noun} of all of the encoded `{bytes}`, which it checks."
            ))
            .with_comment("")
            .with_comment(" @throws DecodeException if the bytes are not an encoding of a value")
            .with_annotation(self.throws(file, "DecodeException"))
            .with_expression(format!("of({bytes}, 0, {bytes}.size)")),
        );
        let ref_name: String = self.form_name(file, type_dec, Form::Ref);
        companion.add_function(
            self.gen_static(
                file,
                Signature::from("of")
                    .with_result(name)
                    .with_param(Var::from((bytes, file.kt("ByteArray"))))
                    .with_param(Var::from((start, int.as_str())))
                    .with_param(Var::from((end, int.as_str()))),
            )
            .with_comment(format!(
                " Creates a {noun} of the encoded value in the `{bytes}` from the `{start}` to the \
                 `{end}`, which it checks."
            ))
            .with_comment("")
            .with_comment(" @throws DecodeException if the bytes are not an encoding of a value")
            .with_annotation(self.throws(file, "DecodeException"))
            .with_literal(format!(
                "{}.checkFromToIndex({start}, {end}, {bytes}.size)",
                file.util("Objects")
            ))
            .with_literal(format!(
                "{ref_name}.validate({bytes}, {start}, {end}, {}.MAX_NESTED_LEVELS)",
                file.rt("Packet")
            ))
            .with_literal(format!("return {name}({bytes}, {start}, {end})")),
        );
        if let Some(validate) = validate {
            companion.add_function(validate);
        }
        let native: String = self.native_name(file, type_dec);
        for function in self.gen_bytes_functions(file, type_dec, &native, names, form) {
            class.add_function(function);
        }
        (class, companion)
    }

    /// Generates the `asRef` function of a buf or a mut.
    fn gen_as_ref(
        &self,
        file: &JvmFile<'_>,
        type_dec: &TypeDec,
        names: &FormNames,
        is_range: bool,
    ) -> Function {
        let ref_name: String = self.form_name(file, type_dec, Form::Ref);
        let bytes: &str = names.bytes.as_str();
        let range: String = if is_range {
            format!("{bytes}, {}, {}", names.start, names.end)
        } else {
            format!("{bytes}, 0, {bytes}.size")
        };
        Function::from(Signature::from("asRef").with_result(ref_name.as_str()))
            .with_comment(
                " Gets a ref of the bytes, which sees the setters that don't resize them.",
            )
            .with_expression(format!("{ref_name}.VIEWER.view({range})"))
    }

    /// Generates the functions of the `form` of bytes that decode and encode them.
    ///
    /// # Note
    /// - The bytes are a range of a ref or a mut, or the whole array of a buf.
    /// - A ref copies itself to a buf.
    fn gen_bytes_functions(
        &self,
        file: &JvmFile<'_>,
        type_dec: &TypeDec,
        native: &str,
        names: &FormNames,
        form: Form,
    ) -> Vec<Function> {
        let is_range: bool = form != Form::Buf;
        let locals: Locals = Locals::new(file);
        let writer: &str = locals.writer.as_str();
        let bytes: &str = names.bytes.as_str();
        let (start, end): (String, String) = if is_range {
            (names.start.clone(), names.end.clone())
        } else {
            ("0".to_string(), format!("{bytes}.size"))
        };
        let length: String = if is_range {
            format!("{end} - {start}")
        } else {
            end.clone()
        };
        let mut functions: Vec<Function> = vec![
            Function::from(Signature::from("decode").with_result(native))
                .with_comment(" Decodes the value.")
                .with_expression(format!(
                    "{}.decode({native}.{}, {bytes}, {start}, {end})",
                    file.rt("codec.Views"),
                    Self::CODEC_FIELD
                )),
        ];
        if form == Form::Ref {
            let buf: String = self.form_name(file, type_dec, Form::Buf);
            functions.push(
                Function::from(Signature::from("toBuf").with_result(buf.as_str()))
                    .with_comment(" Copies the bytes to a buf.")
                    .with_expression(format!("{buf}.from(this)")),
            );
        }
        let copy: String = if is_range {
            format!("{bytes}.copyOfRange({start}, {end})")
        } else {
            format!("{bytes}.clone()")
        };
        functions.push(
            Function::from(Signature::from("encode").with_result(file.kt("ByteArray")))
                .with_comment(" Copies the bytes.")
                .with_expression(copy),
        );
        functions.push(
            Function::from(Signature::from("encodedLength").with_result(file.kt("Int")))
                .with_comment(" Gets the number of bytes.")
                .with_expression(length.clone()),
        );
        functions.push(
            self.gen_encode_signature(file, &locals)
                .with_literal(format!("{writer}.writeBytes({bytes}, {start}, {length})")),
        );
        functions
    }
}

impl KotlinGenerator {
    //! Bufs

    /// Generates the class of a buf, without its setters, and its companion object.
    pub(crate) fn gen_buf_class(
        &self,
        file: &JvmFile<'_>,
        type_dec: &TypeDec,
        names: &FormNames,
        getters: &[Getter],
    ) -> (Class, Object) {
        let locals: Locals = Locals::new(file);
        let bytes: &str = locals.bytes.as_str();
        let writer: &str = locals.writer.as_str();
        let value: &str = locals.value.as_str();
        let name: &str = file.type_name();
        let native: String = self.native_name(file, type_dec);
        let ref_name: String = self.form_name(file, type_dec, Form::Ref);
        let kotlin_writer: String = file.rt("Writer");
        let mut class: Class = Class::from(name)
            .with_supertype(self.form_name(file, type_dec, Form::View))
            .with_param(
                Property::from(Var::from((names.bytes.as_str(), file.kt("ByteArray"))))
                    .with_access(Access::Private)
                    .with_mutable(),
            );
        class.set_constructor_access(Access::Private);
        class.add_function(self.gen_as_ref(file, type_dec, names, false));
        self.gen_getters(file, getters, &mut class, true);

        let companion: Object = Object::default()
            .with_function(
                self.gen_static(
                    file,
                    Signature::from("of")
                        .with_result(name)
                        .with_param(Var::from((bytes, file.kt("ByteArray")))),
                )
                .with_comment(format!(
                    " Creates a buf of a copy of the encoded `{bytes}`, which it checks."
                ))
                .with_comment("")
                .with_comment(
                    " @throws DecodeException if the bytes are not an encoding of a value",
                )
                .with_annotation(self.throws(file, "DecodeException"))
                .with_literal(format!(
                    "{ref_name}.validate({bytes}, 0, {bytes}.size, {}.MAX_NESTED_LEVELS)",
                    file.rt("Packet")
                ))
                .with_literal(format!("return {name}({bytes}.clone())")),
            )
            .with_function(
                self.gen_static(
                    file,
                    Signature::from("from")
                        .with_result(name)
                        .with_param(Var::from((
                            value,
                            format!("{}<{native}>", file.rt("Source")).as_str(),
                        ))),
                )
                .with_comment(format!(
                    " Creates a buf of the bytes of the `{value}`, a ref, a buf or a builder."
                ))
                .with_statement(VarInit::from((
                    Var::from((writer, kotlin_writer.as_str())),
                    format!("{kotlin_writer}()"),
                )))
                .with_literal(format!("{value}.encodeTo({writer})"))
                .with_literal(format!("return {name}({writer}.toByteArray())")),
            );
        (class, companion)
    }

    /// Adds the functions of a buf that decode and encode its bytes to its `class`.
    pub(crate) fn add_buf_functions(
        &self,
        file: &JvmFile<'_>,
        type_dec: &TypeDec,
        names: &FormNames,
        class: &mut Class,
    ) {
        let native: String = self.native_name(file, type_dec);
        for function in self.gen_bytes_functions(file, type_dec, &native, names, Form::Buf) {
            class.add_function(function);
        }
    }

    /// Gets the statement that creates a new `writer`.
    pub(crate) fn new_writer(&self, file: &JvmFile<'_>, writer: &str) -> VarInit {
        let kotlin_writer: String = file.rt("Writer");
        VarInit::from((
            Var::from((writer, kotlin_writer.as_str())),
            format!("{kotlin_writer}()"),
        ))
    }

    /// Creates the setter with the `name` and the parameter `value` of the `param_type`.
    pub(crate) fn gen_setter_signature(
        &self,
        name: &str,
        value: &str,
        param_type: &str,
    ) -> Function {
        Function::from(Signature::from(name).with_param(Var::from((value, param_type))))
    }

    /// Generates the `encode` function of a builder.
    pub(crate) fn gen_builder_encode(&self, file: &JvmFile<'_>) -> Function {
        let locals: Locals = Locals::new(file);
        let writer: &str = locals.writer.as_str();
        Function::from(Signature::from("encode").with_result(file.kt("ByteArray")))
            .with_comment(" Encodes the value to new bytes.")
            .with_statement(self.new_writer(file, writer))
            .with_literal(format!("this.encodeTo({writer})"))
            .with_literal(format!("return {writer}.toByteArray()"))
    }
}
