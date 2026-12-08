use crate::Docs;
use crate::csharp::packet::variant::VariantCaseContext;
use crate::csharp::{CSharpContext, CSharpGenerator};
use code_gen::csharp::{
    Access, Class, Constructor, Modifier, Property, Struct, WithAccess, WithBaseTypes,
    WithComments, WithConstructors, WithFunctions, WithModifiers, WithNestedTypes, WithProperties,
    WithVarParams,
};
use code_gen::{Statement, WithStatements};
use proto_packet_tree::{QualifiedNameRef, TypeDec, Variant, VariantCase, WithCaseName};

impl CSharpGenerator {
    //! Variant

    /// Generates the class & the codec of the `variant` with the linked `name`.
    ///
    /// # Note
    /// - The class is abstract, & each case is a class in it.
    pub(crate) fn gen_variant(
        &self,
        context: &CSharpContext,
        name: QualifiedNameRef<'_>,
        type_dec: &TypeDec,
        variant: &Variant,
    ) -> Vec<String> {
        let type_ident: &str = self.type_ident(variant);
        let type_path: String = context.type_path(name);
        let codec_path: String = context.codec_path(name);
        let cases: Vec<VariantCaseContext> = self.variant_cases(variant);
        let mut class: Class = self
            .packet_class(type_path.as_str(), type_ident)
            .with_modifier(Modifier::Abstract)
            .with_constructor(Constructor::from(type_ident).with_access(Access::Private));
        self.add_docs(&mut class, &Docs::of_type(type_dec), None);
        self.add_class_members(&mut class, type_path.as_str(), codec_path.as_str());
        for case in &cases {
            class.add_nested_type(self.case_class(context, type_path.as_str(), case));
        }
        class.add_nested_type(self.unrecognized_class(type_path.as_str()));
        let codec: Struct = self.gen_variant_codec(context, &cases, type_path.as_str(), type_ident);
        vec![class.to_code(), codec.to_code()]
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

    /// Creates the class of a case that the variant with the C# `type_path` doesn't know.
    fn unrecognized_class(&self, type_path: &str) -> Class {
        Class::from("Unrecognized")
            .with_comment(" A case that the type doesn't know, with its tag number and its value.")
            .with_access(Access::Public)
            .with_modifier(Modifier::Sealed)
            .with_base_type(type_path)
            .with_constructor(
                Constructor::from("Unrecognized")
                    .with_comment(
                        " Creates the case with the <paramref name=\"tagNumber\"/> and the \
                         encoded <paramref name=\"value\"/>.",
                    )
                    .with_access(Access::Public)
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

    /// Generates the codec of a variant with the `cases` & the C# `type_path`.
    fn gen_variant_codec(
        &self,
        context: &CSharpContext,
        cases: &[VariantCaseContext],
        type_path: &str,
        type_ident: &str,
    ) -> Struct {
        let compare: String = format!(
            "return global::ProtoPacket.Packet.CompareEncoded<{type_path}, {}>(x, y)",
            self.codec_ident(type_ident)
        );
        self.codec_struct(type_path, type_ident)
            .with_property(self.codec_size(None))
            .with_property(self.codec_property(
                "IsNeverZero",
                "bool",
                "true",
                "Checks if no value is zeros or no bytes.",
            ))
            .with_function(self.gen_variant_write(context, cases, type_path))
            .with_function(self.gen_variant_read(context, cases, type_path))
            .with_function(self.codec_compare(type_path).with_semi(compare))
            .with_function(self.gen_variant_are_equal(context, cases, type_path))
            .with_function(self.gen_variant_hash(context, cases, type_path))
            .with_function(self.gen_variant_write_json(context, cases, type_path))
            .with_function(self.gen_variant_read_json(context, cases, type_path))
    }
}
