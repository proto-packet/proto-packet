use crate::java::{Getter, JavaCase, JavaGenerator, Locals, ValueKind};
use crate::jvm::{CodecConstants, Form, JvmCodecs, JvmFile, JvmGenerator, JvmNames, JvmTypes};
use crate::{Docs, GenError, camel_case, escape};
use code_gen::WithStatements;
use code_gen::java::{
    Access, Class, Constructor, Field, Function, Interface, Modifier, Signature, Var, WithAccess,
    WithAnnotations, WithComments, WithConstructors, WithFields, WithFunctions, WithImplements,
    WithModifiers, WithResult, WithVarParams,
};
use proto_packet_tree::{ModPath, TypeDec, Variant};

impl JavaCase<'_> {
    //! Form Names

    /// Gets the name of the getter of the case in a view. (ex: `asCircle`, `isEmpty`)
    ///
    /// # Note
    /// - A getter named like the function that gets the ref of a buf gets a trailing `_`.
    pub(crate) fn getter_name(&self) -> String {
        let prefix: &str = if self.case.type_tag().is_some() {
            "as"
        } else {
            "is"
        };
        let name: String = format!("{prefix}{}", self.pascal());
        escape(name.as_str(), name == "asRef")
    }

    /// Checks if the case is deprecated.
    fn is_deprecated(&self) -> bool {
        Docs::of_member(self.case).is_deprecated()
    }
}

impl JavaGenerator {
    //! Variant Forms

    /// The names of the functions of a builder of a variant, which a factory of a case can't have.
    const VARIANT_BUILDER_NAMES: &[&str] = &["encode", "encodeTo", "unrecognized"];

    /// Gets the name of the factory of the `case` in a builder. (ex: `circle`)
    fn factory_name(&self, case: &JavaCase) -> String {
        let name: String = camel_case(case.pascal());
        let is_reserved: bool = self.is_keyword(name.as_str())
            || Self::VARIANT_BUILDER_NAMES.contains(&name.as_str())
            || Self::OBJECT_FUNCTION_NAMES.contains(&name.as_str());
        escape(name.as_str(), is_reserved)
    }

    /// Generates the code of the `form` of the `variant`.
    pub(crate) fn gen_variant_form(
        &self,
        file: &JvmFile<'_>,
        mod_path: &ModPath,
        type_dec: &TypeDec,
        variant: &Variant,
        form: Form,
    ) -> Result<String, GenError> {
        let native: String = self.native_name(file, type_dec);
        let cases: Vec<JavaCase<'_>> = self.java_cases(file, mod_path, type_dec, variant)?;
        let code: String = match form {
            Form::View => {
                let getters: Vec<Getter> = self.variant_getters(file, &cases, None);
                let interface: Interface =
                    self.gen_view_interface(file, "Source", &native, &getters);
                self.form_code(file, interface, type_dec, &self.view_summary(&native))
            }
            Form::Ref => {
                let locals: Locals = Locals::new(file);
                let constants: CodecConstants = CodecConstants::default();
                let viewers: CodecConstants = CodecConstants::with_suffix(Self::VIEWER_FIELD);
                let getters: Vec<Getter> = self.variant_getters(file, &cases, Some(&viewers));
                let validate: Function =
                    self.gen_variant_validate(file, &locals, &constants, &cases);
                let class: Class =
                    self.gen_ref_class(file, type_dec, &constants, &viewers, &getters, validate);
                let summary: Vec<String> = vec![format!(
                    " A ref of a {{@link {native}}}: a view of its checked bytes, which reads the \
                     value of its case when it is used."
                )];
                self.form_code(file, class, type_dec, &summary)
            }
            Form::Buf => {
                let throwaway: CodecConstants = CodecConstants::with_suffix(Self::VIEWER_FIELD);
                let getters: Vec<Getter> = self.variant_getters(file, &cases, Some(&throwaway));
                let mut class: Class = self.gen_buf_class(file, type_dec, &getters);
                for case in &cases {
                    class.add_function(self.gen_variant_setter(file, type_dec, case));
                }
                self.add_buf_functions(file, type_dec, &mut class);
                let summary: Vec<String> = vec![format!(
                    " A buf of a {{@link {native}}}: its bytes, which its setters rewrite."
                )];
                self.form_code(file, class, type_dec, &summary)
            }
            Form::Builder => {
                let class: Class = self.gen_variant_builder(file, type_dec, &cases);
                let summary: Vec<String> = vec![format!(
                    " A builder of a {{@link {native}}}, which encodes a case without creating \
                     the variant."
                )];
                self.form_code(file, class, type_dec, &summary)
            }
            Form::Mut | Form::ViewMut => unreachable!("a variant has no mut"),
        };
        Ok(code)
    }

    /// Gets the getters of a view of a variant.
    ///
    /// # Note
    /// - The getters of a view interface have no code, and a ref reads the values with `viewers`.
    fn variant_getters(
        &self,
        file: &JvmFile<'_>,
        cases: &[JavaCase],
        viewers: Option<&CodecConstants>,
    ) -> Vec<Getter> {
        let is_view: bool = viewers.is_none();
        let optional: String = file.util("Optional");
        let mut getters: Vec<Getter> = vec![
            Getter::new("tagNumber", "int".to_string(), "int".to_string())
                .with_comment(" Gets the tag number of the case.")
                .with_comment("")
                .with_comment(" @return the tag number")
                .with_semi(format!(
                    "return {}.enumTag(this.bytes, this.start)",
                    file.rt("codec.Views")
                )),
        ];
        for case in cases {
            let tag_number: u16 = case.tag_number();
            let code: String = format!("<code>{}</code>", case.schema_name());
            let getter: Getter = match case.case.type_tag() {
                Some(type_tag) => {
                    let (ref_type, view_type): (String, String) = if is_view {
                        (
                            String::default(),
                            format!("{optional}<{}>", self.view_arg(file, type_tag)),
                        )
                    } else {
                        (
                            format!("{optional}<{}>", self.view_ref_type(file, type_tag)),
                            String::default(),
                        )
                    };
                    let mut getter: Getter = Getter::new(case.getter_name(), ref_type, view_type)
                        .with_comment(format!(" Gets the value of the {code} case."))
                        .with_comment("")
                        .with_comment(" @return the value, if the value is the case");
                    if let Some(viewers) = viewers {
                        let value: String = self.ref_value(
                            file,
                            viewers,
                            "VALUE",
                            type_tag,
                            ["this.bytes", "this.start + 2", "this.end"],
                        );
                        getter = getter.with_semi(format!(
                            "return this.tagNumber() == {tag_number} ? {optional}.of({value}) : \
                             {optional}.empty()"
                        ));
                    }
                    getter
                }
                None => Getter::new(
                    case.getter_name(),
                    "boolean".to_string(),
                    "boolean".to_string(),
                )
                .with_comment(format!(" Checks if the value is the {code} case."))
                .with_comment("")
                .with_comment(" @return whether it is")
                .with_semi(format!("return this.tagNumber() == {tag_number}")),
            };
            getters.push(getter.with_deprecated(case.is_deprecated()));
        }
        getters
    }

    /// Generates the default getters of the cases of the native interface of a variant.
    pub(crate) fn gen_native_case_getters(
        &self,
        file: &JvmFile<'_>,
        locals: &Locals,
        cases: &[JavaCase],
    ) -> Vec<Function> {
        let that: &str = locals.that.as_str();
        let optional: String = file.util("Optional");
        cases
            .iter()
            .map(|case: &JavaCase| {
                let function: Function = match case.case.type_tag() {
                    Some(type_tag) => self
                        .gen_public_function(
                            case.getter_name().as_str(),
                            format!("{optional}<{}>", self.ref_type(file, type_tag)),
                        )
                        .with_semi(format!(
                            "return this instanceof {} {that} ? {optional}.of({that}.{}()) : \
                             {optional}.empty()",
                            case.name, locals.value
                        )),
                    None => self
                        .gen_public_function(case.getter_name().as_str(), "boolean")
                        .with_semi(format!("return this instanceof {}", case.name)),
                };
                let function: Function = function
                    .with_access(Access::Package)
                    .with_modifier(Modifier::Default)
                    .with_annotation("Override");
                self.deprecate_if(function, case.is_deprecated())
            })
            .collect()
    }
}

impl JavaGenerator {
    //! Variant Bufs

    /// Generates the setter of the `case` of a buf of a variant, which rewrites the bytes.
    fn gen_variant_setter(
        &self,
        file: &JvmFile<'_>,
        type_dec: &TypeDec,
        case: &JavaCase,
    ) -> Function {
        let locals: Locals = Locals::new(file);
        let value: &str = locals.value.as_str();
        let builder: String = self.form_name(file, type_dec, Form::Builder);
        let name: String = format!("set{}", case.pascal());
        let factory: String = self.factory_name(case);
        let mut function: Function = match case.case.type_tag() {
            Some(type_tag) => {
                let param_type: String = self.builder_param_type(file, type_tag);
                let mut function: Function =
                    self.gen_setter_signature(name.as_str(), value, param_type.as_str());
                function.add_comment(format!(
                    " Sets the value to the <code>{}</code> case.",
                    case.schema_name()
                ));
                function.add_comment("");
                function.add_comment(format!(" @param {value} the value of the case"));
                function.with_semi(format!(
                    "this.bytes = {builder}.{factory}({value}).encode()"
                ))
            }
            None => {
                let mut function: Function =
                    Function::from(Signature::from(name)).with_access(Access::Public);
                function.add_comment(format!(
                    " Sets the value to the <code>{}</code> case.",
                    case.schema_name()
                ));
                function.with_semi(format!("this.bytes = {builder}.{factory}().encode()"))
            }
        };
        if case.is_deprecated() {
            self.add_deprecated(&mut function);
        }
        function
    }
}

impl JavaGenerator {
    //! Variant Builders

    /// Generates the class of the builder of a variant, with a factory of each case.
    fn gen_variant_builder(
        &self,
        file: &JvmFile<'_>,
        type_dec: &TypeDec,
        cases: &[JavaCase],
    ) -> Class {
        let locals: Locals = Locals::new(file);
        let writer: &str = locals.writer.as_str();
        let value: &str = locals.value.as_str();
        let tag_number: String = file.local("tagNumber");
        let name: &str = file.type_name();
        let native: String = self.native_name(file, type_dec);
        let encoders: CodecConstants = CodecConstants::with_suffix("ENCODER");
        let consumer: String = format!(
            "{}<{}>",
            file.name("java.util.function.Consumer"),
            file.rt("Writer")
        );
        let mut class: Class = Class::from(name)
            .with_access(Access::Public)
            .with_modifier(Modifier::Final)
            .with_implements(format!("{}<{native}>", file.rt("Source")));
        class.add_field(
            Field::from(("tagNumber", "int"))
                .with_access(Access::Private)
                .with_modifier(Modifier::Final),
        );
        class.add_field(
            Field::from(("value", consumer.as_str()))
                .with_access(Access::Private)
                .with_modifier(Modifier::Final),
        );
        class.add_constructor(
            Constructor::from(name)
                .with_access(Access::Private)
                .with_param(Var::from((tag_number.as_str(), "int")))
                .with_param(Var::from((value, consumer.as_str())))
                .with_semi(format!("this.tagNumber = {tag_number}"))
                .with_semi(format!("this.value = {value}")),
        );
        let objects: String = file.util("Objects");
        for case in cases {
            let factory: String = self.factory_name(case);
            let mut signature: Signature = Signature::from(factory.as_str()).with_result(name);
            if let Some(type_tag) = case.case.type_tag() {
                signature.add_param(Var::from((
                    value,
                    self.builder_param_type(file, type_tag).as_str(),
                )));
            }
            let mut function: Function = Function::from(signature)
                .with_access(Access::Public)
                .with_modifier(Modifier::Static);
            function.add_comment(format!(
                " Creates a builder of the <code>{}</code> case.",
                case.schema_name()
            ));
            function.add_comment("");
            let tag: u16 = case.tag_number();
            let function: Function = match case.case.type_tag() {
                Some(type_tag) => {
                    let kind: ValueKind = self.builder_kind(file, &encoders, "VALUE", type_tag);
                    let stored: String = match &kind {
                        ValueKind::Primitive(primitive) => primitive.to_stored(file, value),
                        _ => value.to_string(),
                    };
                    function.add_comment(format!(" @param {value} the value"));
                    function.add_comment(" @return the builder");
                    if !matches!(kind, ValueKind::Primitive(_)) {
                        function.add_semi(format!("{objects}.requireNonNull({value})"));
                    }
                    let encode: String = self.encode_value(&kind, stored.as_str(), writer);
                    function.with_semi(format!("return new {name}({tag}, {writer} -> {encode})"))
                }
                None => {
                    function.add_comment(" @return the builder");
                    function.with_semi(format!("return new {name}({tag}, null)"))
                }
            };
            class.add_function(self.deprecate_if(function, case.is_deprecated()));
        }
        let known: String = cases
            .iter()
            .map(|case: &JavaCase| format!(", {}", case.tag_number()))
            .collect();
        let byte_list: String = file.rt("types.ByteList");
        class.add_function(
            Function::from(
                Signature::from("unrecognized")
                    .with_result(name)
                    .with_param(Var::from((tag_number.as_str(), "int")))
                    .with_param(Var::from((value, byte_list.as_str()))),
            )
            .with_access(Access::Public)
            .with_modifier(Modifier::Static)
            .with_comment(" Creates a builder of a case the variant doesn't know.")
            .with_comment("")
            .with_comment(format!(" @param {tag_number} the tag number"))
            .with_comment(format!(" @param {value} the encoded value"))
            .with_comment(" @return the builder")
            .with_comment(
                " @throws IllegalArgumentException if the tag number is not from 1 to 65535, or \
                 is known",
            )
            .with_semi(format!(
                "{}.checkUnrecognized({tag_number}{known})",
                file.rt("codec.Named")
            ))
            .with_semi(format!("{objects}.requireNonNull({value})"))
            .with_semi(format!("return new {name}({tag_number}, {value}::writeTo)")),
        );
        class.add_function(
            self.gen_encode_signature(file, &locals)
                .with_semi(format!("{writer}.enter()"))
                .with_semi(format!("{writer}.writeShort(this.tagNumber)"))
                .with_statement(
                    code_gen::java::IfStatement::from("this.value != null")
                        .with_success_statements(
                            code_gen::Block::default()
                                .with_semi(format!("this.value.accept({writer})")),
                        ),
                )
                .with_semi(format!("{writer}.exit()")),
        );
        class.add_function(self.gen_builder_encode(file));
        for constant in self.gen_codec_constants(&encoders) {
            class.add_field(constant);
        }
        class
    }
}
