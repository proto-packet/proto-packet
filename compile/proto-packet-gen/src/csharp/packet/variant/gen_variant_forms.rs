use crate::csharp::packet::forms::FormNames;
use crate::csharp::packet::variant::VariantCaseContext;
use crate::csharp::{CSharpContext, CSharpGenerator, ValueForm};
use code_gen::csharp::{
    Access, Class, Constructor, Function, IfStatement, Modifier, Property, Signature, Struct,
    SwitchCase, SwitchStatement, WithAccess, WithBaseTypes, WithComments, WithConstructors,
    WithFunctions, WithModifiers, WithNestedTypes, WithProperties, WithVarParams,
};
use code_gen::{Block, WithStatements};

impl CSharpGenerator {
    //! Variant Forms

    /// Generates the ref of a variant with the `names` and the `cases`.
    pub(super) fn gen_variant_ref(
        &self,
        context: &CSharpContext,
        names: &FormNames,
        cases: &[VariantCaseContext],
    ) -> Struct {
        let mut result: Struct = self.ref_struct(names).with_property(
            Property::from(("TagNumber", "ushort"))
                .with_comment(" Gets the tag number of the case.")
                .with_access(Access::Public)
                .with_expression(format!("{}.Tag(_bytes.Span)", Self::VARIANTS)),
        );
        for case in cases {
            let tag: u16 = case.tag_number();
            let is_deprecated: bool = case.docs().is_deprecated();
            match case.value_tag() {
                Some(value_tag) => {
                    let signature: Signature = self
                        .try_get_signature(case, context.ref_type_of(value_tag).as_str())
                        .with_result("bool");
                    let other: Block = Block::default()
                        .with_semi("value = default!")
                        .with_semi("return false");
                    let function: Function = Function::from(signature)
                        .with_comment(format!(
                            " Gets the ref of the value of the <c>{}</c> case. Returns \
                             <c>false</c> if it is another case.",
                            case.name()
                        ))
                        .with_access(Access::Public)
                        .with_statement(
                            IfStatement::from(format!("TagNumber != {tag}"))
                                .with_success_statements(other),
                        )
                        .with_semi(format!(
                            "value = {}.ReadRef(_bytes[{}.TagSize..])",
                            context.ref_codec_of(value_tag),
                            Self::VARIANTS
                        ))
                        .with_semi("return true");
                    result.add_function(self.with_obsolete(function, is_deprecated));
                }
                None => {
                    let property: Property =
                        Property::from((format!("Is{}", case.ident()), "bool"))
                            .with_comment(format!(
                                " Checks if it is the <c>{}</c> case.",
                                case.name()
                            ))
                            .with_access(Access::Public)
                            .with_expression(format!("TagNumber == {tag}"));
                    result.add_property(self.with_obsolete(property, is_deprecated));
                }
            }
        }
        let (properties, functions) = self.ref_variant_view(context, names, cases, "");
        for property in properties {
            result.add_property(property);
        }
        for function in functions {
            result.add_function(function);
        }
        result
    }

    /// Generates the buffer of a variant with the `names` and the `cases`.
    pub(super) fn gen_variant_buf(
        &self,
        context: &CSharpContext,
        names: &FormNames,
        cases: &[VariantCaseContext],
    ) -> Class {
        let mut result: Class = self.buf_class(names, false);
        for case in cases {
            let tag: u16 = case.tag_number();
            let mut signature: Signature = Signature::from(format!("Set{}", case.ident()));
            let function: Function = match case.value_tag() {
                Some(value_tag) => {
                    signature.add_param(("value", context.type_of(value_tag)));
                    Function::from(signature)
                        .with_comment(format!(
                            " Sets the value to the <c>{}</c> case with the <paramref \
                             name=\"value\"/>.",
                            case.name()
                        ))
                        .with_semi(format!(
                            "{}.SetCase<{}, {}>(ref _bytes, {tag}, value)",
                            Self::VARIANTS,
                            context.type_of(value_tag),
                            context.codec_of(value_tag)
                        ))
                }
                None => Function::from(signature)
                    .with_comment(format!(
                        " Sets the value to the <c>{}</c> case.",
                        case.name()
                    ))
                    .with_semi(format!(
                        "{}.SetEmptyCase(ref _bytes, {tag})",
                        Self::VARIANTS
                    )),
            };
            let function: Function = function.with_access(Access::Public);
            result.add_function(self.with_obsolete(function, case.docs().is_deprecated()));
        }
        let (properties, functions) = self.ref_variant_view(context, names, cases, "AsRef().");
        for property in properties {
            result.add_property(property);
        }
        for function in functions {
            result.add_function(function);
        }
        result
    }
}

impl CSharpGenerator {
    //! Variant Builder

    /// Generates the builder of a variant with the `names` and the `cases`.
    ///
    /// # Note
    /// - The builder is abstract, and each case is a class in it, like the native variant.
    pub(super) fn gen_variant_builder(
        &self,
        context: &CSharpContext,
        names: &FormNames,
        cases: &[VariantCaseContext],
    ) -> Class {
        let type_ident: &str = names.type_ident();
        let builder_ident: &str = names.builder_ident();
        let mut result: Class = Class::from(builder_ident)
            .with_comment(format!(
                " A builder of an encoded <see cref=\"{type_ident}\"/>, from the values of the \
                 program."
            ))
            .with_access(Access::Public)
            .with_modifier(Modifier::Abstract)
            .with_base_type(self.encoder_interface(names))
            .with_constructor(Constructor::from(builder_ident).with_access(Access::Private));
        self.add_builder_members(&mut result, names, None);
        result.add_property(
            Property::from((
                format!("{}.IsNeverZero", self.encoder_interface(names)),
                "bool",
            ))
            .with_modifier(Modifier::Static)
            .with_expression("true"),
        );
        result.add_function(self.variant_builder_from(context, names, cases));
        result.add_function(self.variant_builder_write(context, names, cases));
        for case in cases {
            result.add_nested_type(self.builder_case_class(context, names, case));
        }
        result.add_nested_type(self.builder_unrecognized_class(names, cases));
        result
    }

    /// Gets the C# path of the class of the `case` of the builder with the `names`.
    fn builder_case_path(&self, names: &FormNames, case: &VariantCaseContext) -> String {
        format!(
            "{}.{}",
            names.builder_path(),
            self.builder_case_ident(case.ident(), names.type_ident())
        )
    }

    /// Creates the `From` function of the builder with the `names` of a variant with the
    /// `cases`.
    fn variant_builder_from(
        &self,
        context: &CSharpContext,
        names: &FormNames,
        cases: &[VariantCaseContext],
    ) -> Function {
        let type_path: &str = names.type_path();
        let mut switch: SwitchStatement = SwitchStatement::from("value");
        for (index, case) in cases.iter().enumerate() {
            let class: String = format!("{type_path}.{}", case.ident());
            let builder: String = self.builder_case_path(names, case);
            let switch_case: SwitchCase = match case.value_tag() {
                Some(value_tag) => {
                    let prefix: String = format!("x{index}_");
                    let value: String =
                        context.builder_of(value_tag, false, "item.Value", prefix.as_str(), 0);
                    SwitchCase::from(format!("{class} item"))
                        .with_semi(format!("return new {builder}({value})"))
                }
                None => SwitchCase::from(class).with_semi(format!("return new {builder}()")),
            };
            switch.add_switch_case(switch_case.with_break(false));
        }
        switch.add_switch_case(
            SwitchCase::from(format!("{type_path}.Unrecognized item"))
                .with_break(false)
                .with_semi(format!(
                    "return new {}.Unrecognized(item.TagNumber, item.Value)",
                    names.builder_path()
                )),
        );
        switch.add_switch_case(self.default_throw());
        self.builder_from(names).with_statement(switch)
    }

    /// Creates the `Write` function of the encoder of the builder with the `names` of a variant
    /// with the `cases`.
    fn variant_builder_write(
        &self,
        context: &CSharpContext,
        names: &FormNames,
        cases: &[VariantCaseContext],
    ) -> Function {
        let mut switch: SwitchStatement = SwitchStatement::from("value");
        for case in cases {
            let tag: String = format!("writer.WriteU16({})", case.tag_number());
            let class: String = self.builder_case_path(names, case);
            let switch_case: SwitchCase = match case.value_tag() {
                Some(value_tag) => SwitchCase::from(format!("{class} item"))
                    .with_semi(tag)
                    .with_semi(self.write_call(
                        ValueForm::Builder,
                        context.builder_encoder_of(value_tag, false).as_str(),
                        context.builder_type_of(value_tag, false).as_str(),
                        "item.Value",
                    )),
                None => SwitchCase::from(class).with_semi(tag),
            };
            switch.add_switch_case(switch_case);
        }
        switch.add_switch_case(
            SwitchCase::from(format!("{}.Unrecognized item", names.builder_path())).with_semi(
                format!(
                    "{}.WriteUnrecognized(ref writer, item.TagNumber, item.Value.Span)",
                    Self::VARIANTS
                ),
            ),
        );
        switch.add_switch_case(self.default_throw());
        self.encoder_write(names)
            .with_semi(Self::BELOW)
            .with_statement(switch)
    }

    /// Creates the class of the builder of the `case` of the variant with the `names`.
    fn builder_case_class(
        &self,
        context: &CSharpContext,
        names: &FormNames,
        case: &VariantCaseContext,
    ) -> Class {
        let ident: String = self.builder_case_ident(case.ident(), names.type_ident());
        let mut class: Class = Class::from(ident.as_str())
            .with_access(Access::Public)
            .with_modifier(Modifier::Sealed)
            .with_base_type(names.builder_path());
        let fallback: String = format!("The <c>{}</c> case.", case.name());
        self.add_docs(&mut class, case.docs(), Some(fallback.as_str()));
        self.add_obsolete(&mut class, case.docs().is_deprecated());
        if let Some(value_tag) = case.value_tag() {
            let value_type: String = context.builder_type_of(value_tag, false);
            class.add_constructor(
                Constructor::from(ident.as_str())
                    .with_comment(" Creates the case with the <paramref name=\"value\"/>.")
                    .with_access(Access::Public)
                    .with_param(("value", value_type.as_str()))
                    .with_semi("Value = value"),
            );
            class.add_property(
                Property::from(("Value", value_type))
                    .with_comment(" Gets the value.")
                    .with_access(Access::Public),
            );
        }
        class
    }

    /// Creates the class of the builder of a case that the variant with the `names` and the `cases`
    /// doesn't know.
    fn builder_unrecognized_class(&self, names: &FormNames, cases: &[VariantCaseContext]) -> Class {
        let memory: &str = CSharpContext::MEMORY;
        Class::from("Unrecognized")
            .with_comment(" A case that the type doesn't know, with its tag number and its value.")
            .with_access(Access::Public)
            .with_modifier(Modifier::Sealed)
            .with_base_type(names.builder_path())
            .with_constructor(
                self.unrecognized_constructor(cases)
                    .with_param(("tagNumber", "ushort"))
                    .with_param(("value", memory))
                    .with_semi("TagNumber = tagNumber")
                    .with_semi("Value = value"),
            )
            .with_property(
                Property::from(("TagNumber", "ushort"))
                    .with_comment(" Gets the tag number.")
                    .with_access(Access::Public),
            )
            .with_property(
                Property::from(("Value", memory))
                    .with_comment(" Gets the encoded value.")
                    .with_access(Access::Public),
            )
    }
}
