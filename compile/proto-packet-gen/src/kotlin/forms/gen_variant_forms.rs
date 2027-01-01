use crate::jvm::{CodecConstants, Form, JvmCodecs, JvmFile, JvmGenerator, JvmNames, JvmTypes};
use crate::kotlin::{FormNames, Getter, KotlinGenerator, Locals, ValueKind};
use crate::{Docs, GenError, camel_case, escape, upper_snake_case};
use code_gen::WithStatements;
use code_gen::kotlin::{
    Access, Class, Function, Interface, Modifier, Object, Property, Signature, Var, WithAccess,
    WithComments, WithCompanion, WithExpression, WithFunctions, WithModifiers, WithProperties,
    WithResult, WithSupertypes, WithVarParams,
};
use proto_packet_tree::{
    ModPath, TypeDec, TypeTag, Variant, VariantCase, WithCaseName, WithDeprecated,
};

/// A case of a variant, with its names in its forms.
struct FormCase<'a> {
    /// The case.
    case: &'a VariantCase,

    /// The name of its class in the native type. (ex: `Circle`)
    class_name: String,

    /// The name without an escape. (ex: `Circle`)
    plain: String,
}

impl FormCase<'_> {
    //! Properties

    /// Gets the tag number.
    fn tag_number(&self) -> u16 {
        self.case.tag_number().get()
    }

    /// Gets the name of the getter of the case in a view. (ex: `asCircle`, `isEmpty`)
    ///
    /// # Note
    /// - A getter named like the function that gets the ref of a buf gets a trailing `_`.
    fn getter_name(&self) -> String {
        let prefix: &str = if self.case.type_tag().is_some() {
            "as"
        } else {
            "is"
        };
        let name: String = format!("{prefix}{}", self.plain);
        escape(name.as_str(), name == "asRef")
    }
}

impl KotlinGenerator {
    //! Variant Cases

    /// The names of the functions of a builder of a variant that a factory of a case can't have.
    const BUILDER_FUNCTION_NAMES: &'static [&'static str] = &["encode", "encodeTo", "unrecognized"];

    /// Gets the cases of the `variant`, with their names in its forms.
    fn form_cases<'a>(
        &self,
        mod_path: &ModPath,
        type_dec: &TypeDec,
        variant: &'a Variant,
    ) -> Result<Vec<FormCase<'a>>, GenError> {
        let names: Vec<String> = self.variant_case_names(mod_path, type_dec, variant.cases())?;
        Ok(variant
            .cases()
            .iter()
            .zip(names)
            .map(|(case, class_name): (&VariantCase, String)| FormCase {
                case,
                plain: class_name.trim_end_matches('_').to_string(),
                class_name,
            })
            .collect())
    }

    /// Gets the name of the factory of the `case` in a builder. (ex: `circle`)
    ///
    /// # Note
    /// - A factory named like a keyword or another function of a builder gets a trailing `_`.
    fn factory_name(&self, case: &FormCase) -> String {
        let name: String = camel_case(case.plain.as_str());
        let is_reserved: bool = self.is_keyword(name.as_str())
            || Self::BUILDER_FUNCTION_NAMES.contains(&name.as_str())
            || Self::OBJECT_FUNCTION_NAMES.contains(&name.as_str());
        escape(name.as_str(), is_reserved)
    }

    /// Gets the type of the value of a case of the `type_tag` a builder or a buf takes.
    ///
    /// # Note
    /// - An optional value is nullable, like the value of the case in the variant.
    fn case_param_type(&self, file: &JvmFile<'_>, type_tag: &TypeTag) -> String {
        match type_tag {
            TypeTag::Option { base } => format!("{}?", self.builder_type(file, base)),
            _ => self.builder_type(file, type_tag),
        }
    }

    /// Gets the doc comment of the getter of the `case`.
    fn case_comments(&self, case: &FormCase) -> Vec<String> {
        let mut property: Property = Property::from(Var::from(("case", "Unit")));
        let fallback: String = format!("The `{}` case.", case.case.case_name().value());
        self.add_comments_or(
            &mut property,
            Docs::of_member(case.case).comments(),
            fallback.as_str(),
        );
        property.comments().to_vec()
    }

    /// Generates the functions of the native `variant` that its view interface declares.
    ///
    /// # Note
    /// - A case is its value, or `null` if the variant is another case.
    /// - An optional value is an `Optional`, so an absent value isn't another case.
    pub(crate) fn gen_variant_view_functions(
        &self,
        file: &JvmFile<'_>,
        mod_path: &ModPath,
        type_dec: &TypeDec,
        variant: &Variant,
    ) -> Result<Vec<Function>, GenError> {
        let mut functions: Vec<Function> = Vec::default();
        for case in self.form_cases(mod_path, type_dec, variant)? {
            let (result, value): (String, String) = match case.case.type_tag() {
                Some(type_tag) => {
                    let value: String = match type_tag {
                        TypeTag::Option { .. } => format!(
                            "(this as? {})?.let {{ {}.ofNullable(it.value) }}",
                            case.class_name,
                            file.util("Optional")
                        ),
                        _ => format!("(this as? {})?.value", case.class_name),
                    };
                    (format!("{}?", self.ref_type(file, type_tag)), value)
                }
                None => (file.kt("Boolean"), format!("this is {}", case.class_name)),
            };
            let mut function: Function =
                Function::from(Signature::from(case.getter_name()).with_result(result))
                    .with_modifier(Modifier::Override)
                    .with_expression(value);
            if case.case.is_deprecated() {
                self.add_deprecated(file, &mut function);
            }
            functions.push(function);
        }
        Ok(functions)
    }
}

impl KotlinGenerator {
    //! Variant Forms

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
        let cases: Vec<FormCase> = self.form_cases(mod_path, type_dec, variant)?;
        let constants: CodecConstants = CodecConstants::default();
        let viewers: CodecConstants = CodecConstants::with_suffix(Self::VIEWER_FIELD);
        let encoders: CodecConstants = CodecConstants::with_suffix("ENCODER");
        let names: FormNames = FormNames::new(self, []);
        let getters: Vec<Getter> = self.variant_getters(file, &viewers, &names, &cases, form);
        let has_deprecated: bool = self.has_deprecated(&getters);
        let code: String = match form {
            Form::View => {
                let interface: Interface =
                    self.gen_view_interface(file, "Source", &native, &getters);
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
                let tagged: Vec<(u16, Option<&TypeTag>)> = cases
                    .iter()
                    .map(|case: &FormCase| (case.tag_number(), case.case.type_tag()))
                    .collect();
                let validate: Function =
                    self.gen_variant_validate(file, &locals, &constants, &tagged);
                let (mut class, companion): (Class, Object) = self.gen_range_class(
                    file,
                    type_dec,
                    &names,
                    &getters,
                    &[&constants, &viewers],
                    Some(validate),
                );
                class.set_companion(companion);
                let summary: Vec<String> = vec![format!(
                    " A ref of a [{native}]: a view of its checked bytes, which reads the case when \
                     it is used."
                )];
                self.form_code(file, class, type_dec, &summary, has_deprecated)
            }
            Form::Buf => {
                let (mut class, companion): (Class, Object) =
                    self.gen_buf_class(file, type_dec, &names, &getters);
                let builder: String = self.form_name(file, type_dec, Form::Builder);
                let value: String = Locals::new(file).value;
                for case in &cases {
                    let factory: String = self.factory_name(case);
                    let name: String = format!("set{}", case.plain);
                    let mut function: Function = match case.case.type_tag() {
                        Some(type_tag) => self
                            .gen_setter_signature(
                                name.as_str(),
                                value.as_str(),
                                self.case_param_type(file, type_tag).as_str(),
                            )
                            .with_literal(format!(
                                "{} = {builder}.{factory}({value}).encode()",
                                names.bytes
                            )),
                        None => Function::from(Signature::from(name.as_str())).with_literal(
                            format!("{} = {builder}.{factory}().encode()", names.bytes),
                        ),
                    };
                    function.add_comment(format!(
                        " Sets the value to the `{}` case.",
                        case.case.case_name().value()
                    ));
                    if case.case.is_deprecated() {
                        self.add_deprecated(file, &mut function);
                    }
                    class.add_function(function);
                }
                self.add_buf_functions(file, type_dec, &names, &mut class);
                class.set_companion(companion);
                let summary: Vec<String> = vec![format!(
                    " A buf of a [{native}]: its bytes, which its setters rewrite."
                )];
                self.form_code(file, class, type_dec, &summary, has_deprecated)
            }
            Form::Mut | Form::ViewMut => unreachable!("a variant has no mut"),
            Form::Builder => {
                let class: Class = self.gen_variant_builder(file, type_dec, &encoders, &cases);
                let summary: Vec<String> = vec![format!(
                    " A builder of a [{native}], which encodes a case without creating the variant."
                )];
                self.form_code(file, class, type_dec, &summary, has_deprecated)
            }
        };
        Ok(code)
    }

    /// Gets the getters of the tag number and the `cases` of a variant, for the `form`.
    fn variant_getters(
        &self,
        file: &JvmFile<'_>,
        viewers: &CodecConstants,
        names: &FormNames,
        cases: &[FormCase],
        form: Form,
    ) -> Vec<Getter> {
        let comments: Vec<String> = vec![" Gets the tag number of the case.".to_string()];
        let mut getters: Vec<Getter> = vec![
            Getter::new("tagNumber", comments, false)
                .with_function()
                .with_type(file.kt("Int"))
                .with_value(form, || {
                    format!(
                        "{}.enumTag({}, {})",
                        file.rt("codec.Views"),
                        names.bytes,
                        names.start
                    )
                }),
        ];
        for case in cases {
            let tag_number: u16 = case.tag_number();
            let getter: Getter = Getter::new(
                case.getter_name(),
                self.case_comments(case),
                case.case.is_deprecated(),
            )
            .with_function();
            getters.push(match case.case.type_tag() {
                Some(type_tag) => getter
                    .with_types(self, file, form, type_tag, "?")
                    .with_value(form, || {
                        let hint: String = upper_snake_case(case.plain.as_str());
                        let start: String = format!("{} + 2", names.start);
                        let value: String = self.ref_value(
                            file,
                            viewers,
                            hint.as_str(),
                            type_tag,
                            [names.bytes.as_str(), start.as_str(), names.end.as_str()],
                        );
                        format!("if (tagNumber() == {tag_number}) {value} else null")
                    }),
                None => getter
                    .with_type(file.kt("Boolean"))
                    .with_value(form, || format!("tagNumber() == {tag_number}")),
            });
        }
        getters
    }
}

impl KotlinGenerator {
    //! Variant Builders

    /// Generates the class of the builder of a variant, with a factory of each case.
    fn gen_variant_builder(
        &self,
        file: &JvmFile<'_>,
        type_dec: &TypeDec,
        encoders: &CodecConstants,
        cases: &[FormCase],
    ) -> Class {
        let locals: Locals = Locals::new(file);
        let writer: &str = locals.writer.as_str();
        let value: &str = locals.value.as_str();
        let name: &str = file.type_name();
        let native: String = self.native_name(file, type_dec);
        let kotlin_writer: String = file.rt("Writer");
        let int: String = file.kt("Int");
        let unit: String = file.kt("Unit");
        let mut class: Class = Class::from(name)
            .with_supertype(format!("{}<{native}>", file.rt("Source")))
            .with_param(
                Property::from(Var::from(("tagNumber", int.as_str()))).with_access(Access::Private),
            )
            .with_param(
                Property::from(Var::from((
                    "value",
                    format!("(({kotlin_writer}) -> {unit})?"),
                )))
                .with_access(Access::Private),
            );
        class.set_constructor_access(Access::Private);
        class.add_function(
            self.gen_encode_signature(file, &locals)
                .with_literal(format!("{writer}.enter()"))
                .with_literal(format!("{writer}.writeShort(this.tagNumber)"))
                .with_literal(format!("this.value?.invoke({writer})"))
                .with_literal(format!("{writer}.exit()")),
        );
        class.add_function(self.gen_builder_encode(file));

        let mut companion: Object = Object::default();
        for case in cases {
            let tag_number: u16 = case.tag_number();
            let mut signature: Signature =
                Signature::from(self.factory_name(case)).with_result(name);
            let body: String = match case.case.type_tag() {
                Some(type_tag) => {
                    signature.add_param(Var::from((value, self.case_param_type(file, type_tag))));
                    let hint: String = upper_snake_case(case.plain.as_str());
                    let kind: ValueKind =
                        self.builder_kind(file, encoders, hint.as_str(), type_tag);
                    let encoded: String = match type_tag {
                        TypeTag::Option { .. } => {
                            format!("{}.ofNullable({value})", file.util("Optional"))
                        }
                        _ => value.to_string(),
                    };
                    format!(
                        "{name}({tag_number}) {{ {writer} -> {} }}",
                        self.encode_value(&kind, encoded.as_str(), writer)
                    )
                }
                None => format!("{name}({tag_number}, null)"),
            };
            let mut function: Function = self
                .gen_static(file, signature)
                .with_comment(format!(
                    " Creates a builder of the `{}` case.",
                    case.case.case_name().value()
                ))
                .with_expression(body);
            if case.case.is_deprecated() {
                self.add_deprecated(file, &mut function);
            }
            companion.add_function(function);
        }
        let tag_number: &str = locals.tag_number.as_str();
        let mut known: Vec<String> = vec![tag_number.to_string()];
        known.extend(
            cases
                .iter()
                .map(|case: &FormCase| case.tag_number().to_string()),
        );
        companion.add_function(
            self.gen_static(
                file,
                Signature::from("unrecognized")
                    .with_result(name)
                    .with_param(Var::from((tag_number, int.as_str())))
                    .with_param(Var::from((value, file.rt("types.ByteList")))),
            )
            .with_comment(" Creates a builder of a case the variant doesn't know.")
            .with_comment("")
            .with_comment(
                " @throws IllegalArgumentException if the tag number isn't from 1 to 65535, or is \
                 known",
            )
            .with_literal(format!(
                "{}.checkUnrecognized({})",
                file.rt("codec.Named"),
                known.join(", ")
            ))
            .with_literal(format!(
                "return {name}({tag_number}) {{ {writer} -> {value}.writeTo({writer}) }}"
            )),
        );
        for property in self.gen_codec_constants(encoders) {
            companion.add_property(property);
        }
        class.set_companion(companion);
        class
    }
}
