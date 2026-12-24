use crate::java::{JavaGenerator, Locals};
use crate::jvm::{CodecConstants, Form, JvmCodecs, JvmContext, JvmFile, JvmGenerator, JvmNames};
use crate::{Docs, GenError};
use code_gen::java::{
    Access, Class, Constructor, Field, Function, Interface, Modifier, Signature, SignatureDec, Var,
    WithAccess, WithAnnotations, WithComments, WithConstructors, WithFields, WithFunctions,
    WithImplements, WithModifiers, WithResult, WithVarParams,
};
use code_gen::{Statement, WithStatements};
use proto_packet_tree::{ModPath, TypeDec};

/// A getter of a view interface, with its code in a ref.
pub(crate) struct Getter {
    /// The name.
    pub(crate) name: String,

    /// The result in a ref, a buf or a mut.
    pub(crate) ref_type: String,

    /// The result in the view interface.
    pub(crate) view_type: String,

    /// The doc comment in the view interface.
    pub(crate) comments: Vec<String>,

    /// Whether the field or the case it gets is deprecated.
    pub(crate) is_deprecated: bool,

    /// The name of its `int` parameter, which only the getter of a field by its tag number has.
    pub(crate) param: Option<String>,

    /// The statements of its code in a ref.
    pub(crate) body: Vec<String>,
}

impl Getter {
    //! Construction

    /// Creates the getter with the `name`, the `result` in a ref and the `view_type`.
    pub(crate) fn new<S>(name: S, ref_type: String, view_type: String) -> Self
    where
        S: Into<String>,
    {
        Self {
            name: name.into(),
            ref_type,
            view_type,
            comments: Vec::default(),
            is_deprecated: false,
            param: None,
            body: Vec::default(),
        }
    }

    /// Adds the doc comment `line`. Returns the getter itself.
    pub(crate) fn with_comment<S>(mut self, line: S) -> Self
    where
        S: Into<String>,
    {
        self.comments.push(line.into());
        self
    }

    /// Adds the `statement` of its code in a ref. Returns the getter itself.
    pub(crate) fn with_semi<S>(mut self, statement: S) -> Self
    where
        S: Into<String>,
    {
        self.body.push(statement.into());
        self
    }

    /// Sets whether it is deprecated. Returns the getter itself.
    pub(crate) fn with_deprecated(mut self, is_deprecated: bool) -> Self {
        self.is_deprecated = is_deprecated;
        self
    }

    /// Sets the name of its `int` parameter. Returns the getter itself.
    pub(crate) fn with_param(mut self, param: String) -> Self {
        self.param = Some(param);
        self
    }
}

impl Getter {
    //! Properties

    /// Gets the signature in a ref, a buf or a mut.
    fn ref_signature(&self) -> Signature {
        let mut signature: Signature =
            Signature::from(self.name.as_str()).with_result(self.ref_type.as_str());
        if let Some(param) = &self.param {
            signature.add_param(Var::from((param.as_str(), "int")));
        }
        signature
    }
}

impl JavaGenerator {
    //! Files

    /// Generates the code of each form of the `type_dec`, by the names of their types.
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
            let file: JvmFile<'a> =
                JvmFile::new::<Self>(context, package.clone(), form.name(type_name.as_str()));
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

    /// Adds the doc comment of the form with the `summary` to the `item`.
    ///
    /// # Note
    /// - The form of a deprecated type is deprecated.
    /// - Any other form that uses a deprecated type has the warnings suppressed.
    pub(crate) fn add_form_docs<I>(
        &self,
        file: &JvmFile<'_>,
        item: &mut I,
        type_dec: &TypeDec,
        summary: &[String],
    ) where
        I: WithComments + WithAnnotations,
    {
        for line in summary {
            item.add_comment(line.as_str());
        }
        if Docs::of_type(type_dec).is_deprecated() {
            self.add_deprecated(item);
        } else if file.uses_deprecated() {
            self.add_suppress_deprecation(item);
        }
    }

    /// Gets the code of the `class` with its docs, which are added after its code names the types.
    pub(crate) fn form_code<I>(
        &self,
        file: &JvmFile<'_>,
        mut item: I,
        type_dec: &TypeDec,
        summary: &[String],
    ) -> String
    where
        I: WithComments + WithAnnotations + Statement,
    {
        self.add_form_docs(file, &mut item, type_dec, summary);
        item.to_code()
    }
}

impl JavaGenerator {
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
            .with_access(Access::Public)
            .with_extends(format!("{}<{native}>", file.rt(extends)));
        for getter in getters {
            let mut signature: SignatureDec = SignatureDec::from(
                Signature::from(getter.name.as_str()).with_result(getter.view_type.as_str()),
            );
            for line in &getter.comments {
                signature.add_comment(line.as_str());
            }
            if getter.is_deprecated {
                self.add_deprecated(&mut signature);
            }
            interface.add_signature_dec(signature);
        }
        interface
    }

    /// Gets the summary of the doc comment of a view interface.
    pub(crate) fn view_summary(&self, native: &str) -> Vec<String> {
        vec![
            format!(" The getters of a {{@link {native}}}, which its ref and its buf share."),
            "".to_string(),
            " <p>A collection of a value holds its values, and of a form holds their forms."
                .to_string(),
        ]
    }
}

impl JavaGenerator {
    //! Refs

    /// Generates the class of a ref, with the `getters` and the `validate` function.
    ///
    /// # Note
    /// - The `constants` are the codecs the validate function uses, and the `viewers` the getters.
    pub(crate) fn gen_ref_class(
        &self,
        file: &JvmFile<'_>,
        type_dec: &TypeDec,
        constants: &CodecConstants,
        viewers: &CodecConstants,
        getters: &[Getter],
        validate: Function,
    ) -> Class {
        let locals: Locals = Locals::new(file);
        let name: &str = file.type_name();
        let native: String = self.native_name(file, type_dec);
        let viewer: String = file.rt("codec.Viewer");
        let mut class: Class = Class::from(name)
            .with_access(Access::Public)
            .with_modifier(Modifier::Final)
            .with_implements(self.form_name(file, type_dec, Form::View));
        class.add_field(
            Field::from(("VIEWER", format!("{viewer}<{name}>")))
                .with_comment(" Views checked bytes, for the getters of the refs that hold one.")
                .with_access(Access::Public)
                .with_modifier(Modifier::Static)
                .with_modifier(Modifier::Final)
                .with_initializer(format!("{name}::new")),
        );
        for field in self.gen_codec_constants(constants) {
            class.add_field(field);
        }
        for field in self.gen_codec_constants(viewers) {
            class.add_field(field);
        }
        for field in self.gen_view_fields() {
            class.add_field(field);
        }
        class.add_constructor(self.gen_view_constructor(file));
        let of_all: Function = self.gen_of_all(file, &locals, name, "ref");
        class.add_function(of_all);
        class.add_function(
            self.gen_of_range(file, &locals, name, "ref")
                .with_semi(format!(
                    "validate({}, {}, {}, {}.MAX_NESTED_LEVELS)",
                    locals.bytes,
                    locals.start,
                    locals.end,
                    file.rt("Packet")
                ))
                .with_semi(format!(
                    "return new {name}({}, {}, {})",
                    locals.bytes, locals.start, locals.end
                )),
        );
        class.add_function(validate);
        for getter in getters {
            let mut function: Function = Function::from(getter.ref_signature())
                .with_access(Access::Public)
                .with_annotation("Override");
            if getter.is_deprecated {
                function.add_annotation("Deprecated");
            }
            for statement in &getter.body {
                function.add_semi(statement.as_str());
            }
            class.add_function(function);
        }
        for function in self.gen_view_functions(file, type_dec, &native, "this.bytes", true) {
            class.add_function(function);
        }
        class
    }

    /// Generates the fields of a view of a range of bytes.
    fn gen_view_fields(&self) -> Vec<Field> {
        ["bytes", "start", "end"]
            .into_iter()
            .map(|name: &str| {
                let java_type: &str = if name == "bytes" { "byte[]" } else { "int" };
                Field::from((name, java_type))
                    .with_access(Access::Private)
                    .with_modifier(Modifier::Final)
            })
            .collect()
    }

    /// Generates the private constructor of a view of a range of bytes.
    fn gen_view_constructor(&self, file: &JvmFile<'_>) -> Constructor {
        let locals: Locals = Locals::new(file);
        let mut constructor: Constructor = Constructor::from(file.type_name())
            .with_access(Access::Private)
            .with_param(Var::from((locals.bytes.as_str(), "byte[]")))
            .with_param(Var::from((locals.start.as_str(), "int")))
            .with_param(Var::from((locals.end.as_str(), "int")));
        constructor.add_semi(format!("this.bytes = {}", locals.bytes));
        constructor.add_semi(format!("this.start = {}", locals.start));
        constructor.add_semi(format!("this.end = {}", locals.end));
        constructor
    }

    /// Creates the static `of` function of a form of a whole byte array.
    pub(crate) fn gen_of_all(
        &self,
        file: &JvmFile<'_>,
        locals: &Locals,
        name: &str,
        noun: &str,
    ) -> Function {
        let bytes: &str = locals.bytes.as_str();
        let mut function: Function = Function::from(
            Signature::from("of")
                .with_result(name)
                .with_param(Var::from((bytes, "byte[]")))
                .with_throws(file.rt("DecodeException")),
        )
        .with_access(Access::Public)
        .with_modifier(Modifier::Static);
        function.add_comment(format!(
            " Creates a {noun} of an encoded value, which it checks."
        ));
        function.add_comment("");
        function.add_comment(format!(" @param {bytes} the encoded value"));
        function.add_comment(format!(" @return the {noun}"));
        function
            .add_comment(" @throws DecodeException if the bytes are not an encoding of a value");
        function.with_semi(format!("return of({bytes}, 0, {bytes}.length)"))
    }

    /// Creates the static `of` function of a form of a range of bytes, without its statements.
    pub(crate) fn gen_of_range(
        &self,
        file: &JvmFile<'_>,
        locals: &Locals,
        name: &str,
        noun: &str,
    ) -> Function {
        let mut function: Function = Function::from(
            Signature::from("of")
                .with_result(name)
                .with_param(Var::from((locals.bytes.as_str(), "byte[]")))
                .with_param(Var::from((locals.start.as_str(), "int")))
                .with_param(Var::from((locals.end.as_str(), "int")))
                .with_throws(file.rt("DecodeException")),
        )
        .with_access(Access::Public)
        .with_modifier(Modifier::Static);
        function.add_comment(format!(
            " Creates a {noun} of an encoded value in the bytes, which it checks."
        ));
        function.add_comment("");
        function.add_comment(format!(" @param {} the bytes", locals.bytes));
        function.add_comment(format!(" @param {} the start of the value", locals.start));
        function.add_comment(format!(" @param {} the end of the value", locals.end));
        function.add_comment(format!(" @return the {noun}"));
        function
            .add_comment(" @throws DecodeException if the bytes are not an encoding of a value");
        function.with_semi(format!(
            "{}.checkFromToIndex({}, {}, {}.length)",
            file.util("Objects"),
            locals.start,
            locals.end,
            locals.bytes
        ))
    }

    /// Generates the functions of a form of the bytes in the `range` that decode and encode them.
    ///
    /// # Note
    /// - The `range` is the bytes of a ref or a mut, or the whole array of a buf.
    /// - A ref copies itself to a buf.
    pub(crate) fn gen_view_functions(
        &self,
        file: &JvmFile<'_>,
        type_dec: &TypeDec,
        native: &str,
        bytes: &str,
        is_range: bool,
    ) -> Vec<Function> {
        let locals: Locals = Locals::new(file);
        let writer: &str = locals.writer.as_str();
        let (start, length): (&str, &str) = if is_range {
            ("this.start", "this.end - this.start")
        } else {
            ("0", "this.bytes.length")
        };
        let end: String = if is_range {
            "this.end".to_string()
        } else {
            "this.bytes.length".to_string()
        };
        let mut functions: Vec<Function> = Vec::default();
        functions.push(
            self.gen_public_function("decode", native)
                .with_comment(" Decodes the value.")
                .with_comment("")
                .with_comment(" @return the value")
                .with_semi(format!(
                    "return {}.decode({native}.{}, {bytes}, {start}, {end})",
                    file.rt("codec.Views"),
                    Self::CODEC_FIELD
                )),
        );
        if file.type_name().ends_with("Ref") {
            let buf: String = self.form_name(file, type_dec, Form::Buf);
            functions.push(
                self.gen_public_function("toBuf", buf.as_str())
                    .with_comment(" Copies the bytes to a buf.")
                    .with_comment("")
                    .with_comment(" @return the buf")
                    .with_semi(format!("return {buf}.from(this)")),
            );
        }
        functions.push(
            self.gen_public_function("encode", "byte[]")
                .with_comment(" Copies the bytes.")
                .with_comment("")
                .with_comment(" @return the encoded value")
                .with_semi(if is_range {
                    format!(
                        "return {}.copyOfRange({bytes}, {start}, {end})",
                        file.util("Arrays")
                    )
                } else {
                    format!("return {bytes}.clone()")
                }),
        );
        functions.push(
            self.gen_public_function("encodedLength", "int")
                .with_comment(" Gets the number of bytes.")
                .with_comment("")
                .with_comment(" @return the length of the encoded value")
                .with_semi(format!("return {length}")),
        );
        functions.push(
            self.gen_encode_signature(file, &locals)
                .with_semi(format!("{writer}.writeBytes({bytes}, {start}, {length})")),
        );
        functions
    }
}

impl JavaGenerator {
    //! Bufs and Muts

    /// Generates the getters of a buf or a mut, which get the values from a ref of its bytes.
    pub(crate) fn gen_delegate_getters(&self, getters: &[Getter]) -> Vec<Function> {
        getters
            .iter()
            .map(|getter: &Getter| {
                let mut function: Function = Function::from(getter.ref_signature())
                    .with_access(Access::Public)
                    .with_annotation("Override");
                if getter.is_deprecated {
                    function.add_annotation("Deprecated");
                }
                function.with_semi(format!(
                    "return this.asRef().{}({})",
                    getter.name,
                    getter.param.as_deref().unwrap_or_default()
                ))
            })
            .collect()
    }

    /// Generates the `asRef` function of a buf or a mut of the bytes in the `range`.
    pub(crate) fn gen_as_ref(
        &self,
        file: &JvmFile<'_>,
        type_dec: &TypeDec,
        range: &str,
    ) -> Function {
        let ref_name: String = self.form_name(file, type_dec, Form::Ref);
        self.gen_public_function("asRef", ref_name.as_str())
            .with_comment(
                " Gets a ref of the bytes, which sees the setters that don't resize them.",
            )
            .with_comment("")
            .with_comment(" @return the ref")
            .with_semi(format!("return {ref_name}.VIEWER.view({range})"))
    }

    /// Generates the class of a buf, without its setters.
    pub(crate) fn gen_buf_class(
        &self,
        file: &JvmFile<'_>,
        type_dec: &TypeDec,
        getters: &[Getter],
    ) -> Class {
        let locals: Locals = Locals::new(file);
        let bytes: &str = locals.bytes.as_str();
        let writer: &str = locals.writer.as_str();
        let value: &str = locals.value.as_str();
        let name: &str = file.type_name();
        let native: String = self.native_name(file, type_dec);
        let ref_name: String = self.form_name(file, type_dec, Form::Ref);
        let java_writer: String = file.rt("Writer");
        let mut class: Class = Class::from(name)
            .with_access(Access::Public)
            .with_modifier(Modifier::Final)
            .with_implements(self.form_name(file, type_dec, Form::View));
        class.add_field(Field::from(("bytes", "byte[]")).with_access(Access::Private));
        class.add_constructor(
            Constructor::from(name)
                .with_access(Access::Private)
                .with_param(Var::from((bytes, "byte[]")))
                .with_semi(format!("this.bytes = {bytes}")),
        );
        let mut of: Function = Function::from(
            Signature::from("of")
                .with_result(name)
                .with_param(Var::from((bytes, "byte[]")))
                .with_throws(file.rt("DecodeException")),
        )
        .with_access(Access::Public)
        .with_modifier(Modifier::Static);
        of.add_comment(" Creates a buf of a copy of an encoded value, which it checks.");
        of.add_comment("");
        of.add_comment(format!(" @param {bytes} the encoded value"));
        of.add_comment(" @return the buf");
        of.add_comment(" @throws DecodeException if the bytes are not an encoding of a value");
        class.add_function(
            of.with_semi(format!(
                "{ref_name}.validate({bytes}, 0, {bytes}.length, {}.MAX_NESTED_LEVELS)",
                file.rt("Packet")
            ))
            .with_semi(format!("return new {name}({bytes}.clone())")),
        );
        let mut from: Function = Function::from(
            Signature::from("from")
                .with_result(name)
                .with_param(Var::from((
                    value,
                    format!("{}<{native}>", file.rt("Source")).as_str(),
                ))),
        )
        .with_access(Access::Public)
        .with_modifier(Modifier::Static);
        from.add_comment(" Creates a buf of the bytes of a value, a ref, a buf or a builder.");
        from.add_comment("");
        from.add_comment(format!(" @param {value} the value"));
        from.add_comment(" @return the buf");
        class.add_function(
            from.with_semi(format!("{java_writer} {writer} = new {java_writer}()"))
                .with_semi(format!("{value}.encodeTo({writer})"))
                .with_semi(format!("return new {name}({writer}.toByteArray())")),
        );
        class.add_function(self.gen_as_ref(file, type_dec, "this.bytes, 0, this.bytes.length"));
        for function in self.gen_delegate_getters(getters) {
            class.add_function(function);
        }
        class
    }

    /// Adds the `decode`, `encode`, `encodedLength` and `encodeTo` functions of a buf to its
    /// `class`.
    pub(crate) fn add_buf_functions(
        &self,
        file: &JvmFile<'_>,
        type_dec: &TypeDec,
        class: &mut Class,
    ) {
        let native: String = self.native_name(file, type_dec);
        for function in self.gen_view_functions(file, type_dec, &native, "this.bytes", false) {
            class.add_function(function);
        }
    }

    /// Gets the statements that encode the `value` of a parameter to a new writer.
    pub(crate) fn new_writer(&self, file: &JvmFile<'_>, writer: &str) -> String {
        let java_writer: String = file.rt("Writer");
        format!("{java_writer} {writer} = new {java_writer}()")
    }

    /// Creates the public function with the `name` and the parameter `value` of the `param_type`.
    pub(crate) fn gen_setter_signature(
        &self,
        name: &str,
        value: &str,
        param_type: &str,
    ) -> Function {
        Function::from(Signature::from(name).with_param(Var::from((value, param_type))))
            .with_access(Access::Public)
    }

    /// Adds the `@Deprecated` annotation to the `function` if `is_deprecated`.
    pub(crate) fn deprecate_if(&self, mut function: Function, is_deprecated: bool) -> Function {
        if is_deprecated {
            self.add_deprecated(&mut function);
        }
        function
    }
}
