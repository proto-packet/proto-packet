use crate::Docs;
use crate::csharp::packet::forms::FormNames;
use crate::csharp::packet::variant::VariantCaseContext;
use crate::csharp::{CSharpContext, CSharpGenerator};
use code_gen::csharp::{
    Access, Class, Constructor, Interface, Modifier, Property, Struct, WithAccess, WithBaseTypes,
    WithComments, WithConstructors, WithFunctions, WithModifiers, WithNestedTypes, WithProperties,
    WithVarParams,
};
use code_gen::{Statement, WithStatements};
use proto_packet_tree::{
    QualifiedNameRef, TypeDec, Variant, VariantCase, WithCaseName, WithDeprecated,
};

impl CSharpGenerator {
    //! Variant

    /// Generates the class, the codec and the forms of the `variant` with the linked `name`.
    ///
    /// # Note
    /// - The class is abstract, and each case is a class in it.
    pub(crate) fn gen_variant(
        &self,
        context: &CSharpContext,
        name: QualifiedNameRef<'_>,
        type_dec: &TypeDec,
        variant: &Variant,
    ) -> Vec<String> {
        let type_ident: &str = self.type_ident(variant);
        let names: FormNames = self.form_names(context, name, type_ident);
        let type_path: &str = names.type_path();
        let cases: Vec<VariantCaseContext> = self.variant_cases(variant);
        let mut class: Class = self
            .packet_class(type_path, type_ident)
            .with_modifier(Modifier::Abstract)
            .with_base_type(names.view_path())
            .with_constructor(Constructor::from(type_ident).with_access(Access::Private));
        let is_deprecated: bool = type_dec.is_deprecated();
        self.add_docs(&mut class, &Docs::of_type(type_dec), None);
        self.add_obsolete(&mut class, is_deprecated);
        let (properties, functions) = self.native_variant_view(context, &names, &cases);
        for property in properties {
            class.add_property(property);
        }
        self.add_class_members(&mut class, type_path, names.codec_path());
        for function in functions {
            class.add_function(function);
        }
        for case in &cases {
            class.add_nested_type(self.case_class(context, type_path, case));
        }
        class.add_nested_type(self.unrecognized_class(type_path, &cases));
        let codec: Struct = self.gen_variant_codec(context, &cases, &names);
        let ref_struct: Struct = self.gen_variant_ref(context, &names, &cases);
        let buf: Class = self.gen_variant_buf(context, &names, &cases);
        let builder: Class = self.gen_variant_builder(context, &names, &cases);
        let view: Interface = self.gen_variant_view(context, &names, &cases);
        vec![
            class.to_code(),
            self.with_obsolete(codec, is_deprecated).to_code(),
            self.with_obsolete(ref_struct, is_deprecated).to_code(),
            self.with_obsolete(buf, is_deprecated).to_code(),
            self.with_obsolete(builder, is_deprecated).to_code(),
            self.with_obsolete(view, is_deprecated).to_code(),
        ]
    }

    /// Gets the cases of the `variant`.
    fn variant_cases<'a>(&self, variant: &'a Variant) -> Vec<VariantCaseContext<'a>> {
        let type_ident: &str = self.type_ident(variant);
        variant
            .cases()
            .iter()
            .map(|case: &VariantCase| {
                let name: &str = case.case_name().value();
                let ident: String = self.case_class_ident(case, type_ident);
                VariantCaseContext::new(
                    name,
                    ident,
                    case.tag_number().get(),
                    case.type_tag(),
                    Docs::of_member(case),
                )
            })
            .collect()
    }

    /// Creates the class of the `case` of the variant with the C# `type_path`.
    fn case_class(
        &self,
        context: &CSharpContext,
        type_path: &str,
        case: &VariantCaseContext,
    ) -> Class {
        let mut class: Class = Class::from(case.ident())
            .with_access(Access::Public)
            .with_modifier(Modifier::Sealed)
            .with_base_type(type_path);
        let fallback: String = format!("The <c>{}</c> case.", case.name());
        self.add_docs(&mut class, case.docs(), Some(fallback.as_str()));
        self.add_obsolete(&mut class, case.docs().is_deprecated());
        if let Some(value_tag) = case.value_tag() {
            let value_type: String = context.type_of(value_tag);
            class.add_constructor(
                Constructor::from(case.ident())
                    .with_comment(" Creates the case with the <paramref name=\"value\"/>.")
                    .with_access(Access::Public)
                    .with_param(("value", value_type.as_str()))
                    .with_semi("Value = value"),
            );
            class.add_property(
                Property::from(("Value", value_type))
                    .with_comment(" Gets or sets the value.")
                    .with_access(Access::Public)
                    .with_accessor("get")
                    .with_accessor("set"),
            );
        }
        class
    }

    /// Creates the class of a case that the variant with the C# `type_path` and the `cases` doesn't
    /// know.
    fn unrecognized_class(&self, type_path: &str, cases: &[VariantCaseContext]) -> Class {
        Class::from("Unrecognized")
            .with_comment(" A case that the type doesn't know, with its tag number and its value.")
            .with_access(Access::Public)
            .with_modifier(Modifier::Sealed)
            .with_base_type(type_path)
            .with_constructor(
                self.unrecognized_constructor(cases)
                    .with_param(("tagNumber", "ushort"))
                    .with_param(("value", "byte[]"))
                    .with_semi("TagNumber = tagNumber")
                    .with_semi("Value = value"),
            )
            .with_property(
                Property::from(("TagNumber", "ushort"))
                    .with_comment(" Gets the tag number.")
                    .with_access(Access::Public),
            )
            .with_property(
                Property::from(("Value", "byte[]"))
                    .with_comment(" Gets the encoded value.")
                    .with_access(Access::Public),
            )
    }

    /// Creates the constructor of a case that the variant with the `cases` doesn't know.
    ///
    /// # Note
    /// - It throws for a tag number of 0 or of one of the `cases`, which would read as another case.
    pub(crate) fn unrecognized_constructor(&self, cases: &[VariantCaseContext]) -> Constructor {
        let known: String = cases
            .iter()
            .map(|case: &VariantCaseContext| format!(", {}", case.tag_number()))
            .collect();
        Constructor::from("Unrecognized")
            .with_comment(
                " Creates the case with the <paramref name=\"tagNumber\"/> and the encoded \
                 <paramref name=\"value\"/>.",
            )
            .with_comment(
                " Throws an <see cref=\"global::System.ArgumentException\"/> if the tag number is 0 \
                 or of a known case.",
            )
            .with_access(Access::Public)
            .with_semi(format!(
                "{}.CheckUnrecognized(tagNumber{known})",
                Self::VARIANTS
            ))
    }

    /// Generates the codec of a variant with the `cases` and the `names`.
    fn gen_variant_codec(
        &self,
        context: &CSharpContext,
        cases: &[VariantCaseContext],
        names: &FormNames,
    ) -> Struct {
        let type_path: &str = names.type_path();
        let type_ident: &str = names.type_ident();
        let compare: String = format!(
            "return global::ProtoPacket.Packet.CompareEncoded<{type_path}, {}>(x, y)",
            self.codec_ident(type_ident)
        );
        self.ref_codec_struct(type_path, type_ident, names.ref_path())
            .with_property(self.codec_size(None))
            .with_property(self.codec_property(
                "IsNeverZero",
                "bool",
                "true",
                "Checks if no value is zeros or no bytes.",
            ))
            .with_function(self.gen_variant_write(context, cases, type_path))
            .with_function(self.gen_variant_read(context, cases, type_path))
            .with_function(self.gen_variant_validate(context, cases))
            .with_function(self.codec_read_ref(names))
            .with_function(self.codec_compare(type_path).with_semi(compare))
            .with_function(self.gen_variant_are_equal(context, cases, type_path))
            .with_function(self.gen_variant_hash(context, cases, type_path))
            .with_function(self.gen_variant_write_json(context, cases, type_path))
            .with_function(self.gen_variant_read_json(context, cases, type_path))
    }
}
