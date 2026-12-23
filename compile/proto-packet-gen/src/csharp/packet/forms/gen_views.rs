use crate::csharp::packet::forms::FormNames;
use crate::csharp::packet::variant::VariantCaseContext;
use crate::csharp::{CSharpContext, CSharpField, CSharpGenerator, ViewSource};
use code_gen::csharp::{
    Function, IfStatement, Interface, Property, Signature, SignatureDec, WithComments,
    WithProperties, WithSignatureDecs, WithVarParams,
};
use code_gen::{Block, WithStatements};
use proto_packet_tree::TypeTag;

impl CSharpGenerator {
    //! Field Views

    /// Generates the view of a struct or a message with the `names` and the `fields`.
    pub(crate) fn gen_fields_view(
        &self,
        context: &CSharpContext,
        names: &FormNames,
        fields: &[CSharpField],
    ) -> Interface {
        let mut view: Interface = self.view_interface(names);
        for field in fields {
            let fallback: String = format!("Gets the <c>{}</c> field.", field.name());
            let mut property: Property =
                Property::from((field.form_ident(), field.view_type(context)));
            self.add_docs(&mut property, field.docs(), Some(fallback.as_str()));
            self.add_obsolete(&mut property, field.docs().is_deprecated());
            view.add_property(property);
        }
        view
    }

    /// Creates the properties of the view with the `names`, of the `fields` of the `source`.
    ///
    /// # Note
    /// - The `receiver` is the C# prefix of a property of the source. (ex: `AsRef().`)
    pub(crate) fn field_view_properties(
        &self,
        context: &CSharpContext,
        names: &FormNames,
        fields: &[CSharpField],
        source: ViewSource,
        receiver: &str,
    ) -> Vec<Property> {
        fields
            .iter()
            .map(|field: &CSharpField| {
                let ident: &str = match source {
                    ViewSource::Native => field.ident(),
                    ViewSource::Ref => field.form_ident(),
                };
                let value: String = format!("{receiver}{ident}");
                let view: String =
                    context.view_of(source, &field.property_tag(), value.as_str(), 0);
                let name: String = format!("{}.{}", names.view_path(), field.form_ident());
                Property::from((name, field.view_type(context))).with_expression(view)
            })
            .collect()
    }
}

impl CSharpGenerator {
    //! Variant Views

    /// Generates the view of a variant with the `names` and the `cases`.
    pub(crate) fn gen_variant_view(
        &self,
        context: &CSharpContext,
        names: &FormNames,
        cases: &[VariantCaseContext],
    ) -> Interface {
        let mut view: Interface = self.view_interface(names).with_property(
            Property::from(("TagNumber", "ushort"))
                .with_comment(" Gets the tag number of the case."),
        );
        for case in cases {
            let is_deprecated: bool = case.docs().is_deprecated();
            match case.value_tag() {
                Some(value_tag) => {
                    let signature: Signature = self
                        .try_get_signature(case, context.view_type_of(value_tag).as_str())
                        .with_result(self.obsolete_line("bool", is_deprecated));
                    view.add_signature_dec(SignatureDec::from(signature).with_comment(format!(
                        " Gets the value of the <c>{}</c> case. Returns <c>false</c> if it is \
                         another case.",
                        case.name()
                    )));
                }
                None => {
                    view.add_property(self.with_obsolete(
                        Property::from((format!("Is{}", case.ident()), "bool")).with_comment(
                            format!(" Checks if it is the <c>{}</c> case.", case.name()),
                        ),
                        is_deprecated,
                    ))
                }
            }
        }
        view
    }

    /// Creates the signature of the `TryGet` function of the `case`, of the C# `value_type`.
    pub(crate) fn try_get_signature(
        &self,
        case: &VariantCaseContext,
        value_type: &str,
    ) -> Signature {
        Signature::from(format!("TryGet{}", case.ident()))
            .with_param(("value", format!("{} {value_type}", Self::MAYBE_NULL)))
    }

    /// Creates the members of the view with the `names` of a native variant with the `cases`.
    pub(crate) fn native_variant_view(
        &self,
        context: &CSharpContext,
        names: &FormNames,
        cases: &[VariantCaseContext],
    ) -> (Vec<Property>, Vec<Function>) {
        let type_path: &str = names.type_path();
        let mut arms: Vec<String> = cases
            .iter()
            .map(|case: &VariantCaseContext| {
                format!("{type_path}.{} => {}", case.ident(), case.tag_number())
            })
            .collect();
        arms.push(format!("{type_path}.Unrecognized item => item.TagNumber"));
        arms.push("_ => 0".to_string());
        let mut properties: Vec<Property> = vec![self.view_property(
            names,
            "TagNumber",
            "ushort",
            format!("this switch {{ {} }}", arms.join(", ")),
        )];
        let mut functions: Vec<Function> = Vec::default();
        for case in cases {
            let class: String = format!("{type_path}.{}", case.ident());
            match case.value_tag() {
                Some(value_tag) => {
                    let condition: String = format!("this is {class} item");
                    let value: String =
                        context.view_of(ViewSource::Native, value_tag, "item.Value", 0);
                    functions
                        .push(self.view_try_get(context, names, case, value_tag, condition, value));
                }
                None => properties.push(self.view_property(
                    names,
                    format!("Is{}", case.ident()).as_str(),
                    "bool",
                    format!("this is {class}"),
                )),
            }
        }
        (properties, functions)
    }

    /// Creates the members of the view with the `names` of a ref of a variant with the `cases`.
    ///
    /// # Note
    /// - The `receiver` is the C# prefix of a member of the ref. (ex: `AsRef().`)
    pub(crate) fn ref_variant_view(
        &self,
        context: &CSharpContext,
        names: &FormNames,
        cases: &[VariantCaseContext],
        receiver: &str,
    ) -> (Vec<Property>, Vec<Function>) {
        let mut properties: Vec<Property> =
            vec![self.view_property(names, "TagNumber", "ushort", format!("{receiver}TagNumber"))];
        let mut functions: Vec<Function> = Vec::default();
        for case in cases {
            match case.value_tag() {
                Some(value_tag) => {
                    let ref_type: String = context.ref_type_of(value_tag);
                    let try_get: String = format!("{receiver}TryGet{}", case.ident());
                    if ref_type == context.view_type_of(value_tag) {
                        functions.push(
                            Function::from(
                                self.view_try_get_signature(context, names, case, value_tag),
                            )
                            .with_semi(format!("return {try_get}(out value)")),
                        );
                        continue;
                    }
                    let condition: String = format!("{try_get}(out {ref_type} item)");
                    let value: String = context.view_of(ViewSource::Ref, value_tag, "item", 0);
                    functions
                        .push(self.view_try_get(context, names, case, value_tag, condition, value));
                }
                None => {
                    let name: String = format!("Is{}", case.ident());
                    let value: String = format!("{receiver}{name}");
                    properties.push(self.view_property(names, name.as_str(), "bool", value));
                }
            }
        }
        (properties, functions)
    }

    /// Creates the property of the view with the `names` with the `name`, the `result` and the
    /// `value`.
    fn view_property(
        &self,
        names: &FormNames,
        name: &str,
        result: &str,
        value: String,
    ) -> Property {
        Property::from((format!("{}.{name}", names.view_path()), result)).with_expression(value)
    }

    /// Creates the signature of the `TryGet` function of the view with the `names` of the `case`
    /// of the `value_tag`.
    fn view_try_get_signature(
        &self,
        context: &CSharpContext,
        names: &FormNames,
        case: &VariantCaseContext,
        value_tag: &TypeTag,
    ) -> Signature {
        let value_type: String = context.view_type_of(value_tag);
        Signature::from(format!("{}.TryGet{}", names.view_path(), case.ident()))
            .with_result("bool")
            .with_param(("value", format!("{} {value_type}", Self::MAYBE_NULL)))
    }

    /// Creates the `TryGet` function of the view with the `names` of the `case` of the `value_tag`.
    ///
    /// # Note
    /// - The `condition` binds the value of the case to `item`, and the `value` is its view.
    fn view_try_get(
        &self,
        context: &CSharpContext,
        names: &FormNames,
        case: &VariantCaseContext,
        value_tag: &TypeTag,
        condition: String,
        value: String,
    ) -> Function {
        Function::from(self.view_try_get_signature(context, names, case, value_tag))
            .with_statement(
                IfStatement::from(condition).with_success_statements(
                    Block::default()
                        .with_semi(format!("value = {value}"))
                        .with_semi("return true"),
                ),
            )
            .with_semi("value = default!")
            .with_semi("return false")
    }
}
