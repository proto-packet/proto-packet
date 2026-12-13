use crate::FieldLayout;
use crate::python::{
    ElementField, ElementSet, FieldPlan, ModuleContext, ModuleSections, PyCode, PyType,
    PythonGenerator, StructPlan,
};
use proto_packet_tree::{Message, MessageField, TypeDec, Variant, VariantCase, WithTypeTag};

/// A field of the forms of a struct or a message.
#[derive(Debug)]
struct FormField {
    /// The name of the attribute.
    attr: String,

    /// The index in the fields of the codec.
    index: usize,

    /// The type a `Ref` reads.
    ref_type: PyType,

    /// The type a `View` has, which a setter takes.
    view_type: PyType,
}

impl PythonGenerator {
    //! Gen Forms

    /// Adds the forms of the struct of the `plan` to the `sections`: `View`, `ViewMut`, `Ref`, `Mut`
    /// & `Buf`.
    ///
    /// # Note
    /// - The `Mut` sets the fields in whole bytes & the bits, & the `Buf` sets the tail too.
    /// - The `Mut` sets an element of an array in whole bytes, & the `Buf` of the tail too.
    pub(crate) fn gen_struct_forms(
        &self,
        context: &ModuleContext<'_>,
        sections: &mut ModuleSections,
        plan: &StructPlan<'_>,
        type_dec: &TypeDec,
    ) {
        let class: &str = plan.class.as_str();
        let fields: Vec<FormField> = plan
            .fields
            .iter()
            .enumerate()
            .map(|(index, field): (usize, &FieldPlan<'_>)| FormField {
                attr: field.attr.clone(),
                index,
                ref_type: self.ref_type(context, field.field.type_tag()),
                view_type: self.view_type(context, field.field.type_tag()),
            })
            .collect();
        let (tail, fixed): (Vec<&FormField>, Vec<&FormField>) =
            fields.iter().partition(|field: &&FormField| {
                matches!(plan.fields[field.index].layout, FieldLayout::Tail { .. })
            });
        let all: Vec<&FormField> = fields.iter().collect();
        let arrays: Vec<ElementField<'_>> = self.struct_element_fields(plan, true);
        let collections: Vec<ElementField<'_>> = self.struct_element_fields(plan, false);
        sections.forms.push(self.view_class(class, &all, type_dec));
        sections.forms.push(self.form_class(
            format!("{class}ViewMut"),
            &[format!("{class}View"), "typing.Protocol".to_string()],
            format!(
                "The fields of a `{class}` that are set in place, which its `Mut` & its `Buf` set."
            ),
            type_dec,
            |code: &mut PyCode| {
                self.add_protocol_setters(code, &fixed);
                self.add_element_setters(context, code, &arrays, ElementSet::Protocol);
            },
        ));
        sections.forms.push(self.form_class(
            format!("{class}Ref"),
            &[format!("pp.StructRef[{class}]")],
            format!("The encoded bytes of a `{class}`, read in place."),
            type_dec,
            |code: &mut PyCode| self.add_getters(code, &all),
        ));
        sections.forms.push(self.form_class(
            format!("{class}Mut"),
            &[format!("pp.StructMut[{class}]"), format!("{class}Ref")],
            format!(
                "The encoded bytes of a `{class}` that can change, whose fixed-size fields are set."
            ),
            type_dec,
            |code: &mut PyCode| {
                self.add_setters(code, &fixed);
                self.add_element_setters(context, code, &arrays, ElementSet::InPlace);
            },
        ));
        sections.forms.push(self.form_class(
            format!("{class}Buf"),
            &[
                format!("pp.StructBuf[{class}, {class}View]"),
                format!("{class}Mut"),
            ],
            format!("The owned encoded bytes of a `{class}`, whose fields are set."),
            type_dec,
            |code: &mut PyCode| {
                self.add_setters(code, &tail);
                self.add_element_setters(context, code, &collections, ElementSet::Rewritten);
            },
        ));
    }

    /// Adds the forms of the `message` to the `sections`: its `View`, `Ref` & `Buf`.
    pub(crate) fn gen_message_forms(
        &self,
        context: &ModuleContext<'_>,
        sections: &mut ModuleSections,
        message: &Message,
        type_dec: &TypeDec,
    ) {
        let class: String = self.class_name(message);
        let fields: Vec<FormField> = message
            .fields()
            .iter()
            .enumerate()
            .map(|(index, field): (usize, &MessageField)| FormField {
                attr: self.field_attr(field, true),
                index,
                ref_type: self.optional_ref_type(context, field.type_tag()),
                view_type: self.optional_view_type(context, field.type_tag()),
            })
            .collect();
        let all: Vec<&FormField> = fields.iter().collect();
        let collections: Vec<ElementField<'_>> = self.message_element_fields(message);
        sections.forms.push(self.view_class(&class, &all, type_dec));
        sections.forms.push(self.form_class(
            format!("{class}Ref"),
            &[format!("pp.MessageRef[{class}]")],
            format!("The encoded bytes of a `{class}`, read in place."),
            type_dec,
            |code: &mut PyCode| self.add_getters(code, &all),
        ));
        sections.forms.push(self.form_class(
            format!("{class}Buf"),
            &[
                format!("pp.MessageBuf[{class}, {class}View]"),
                format!("{class}Ref"),
            ],
            format!("The owned encoded bytes of a `{class}`, whose fields are set."),
            type_dec,
            |code: &mut PyCode| {
                self.add_setters(code, &all);
                self.add_element_setters(context, code, &collections, ElementSet::Rewritten);
            },
        ));
    }

    /// Adds the forms of the `variant` to the `sections`: its `View`, `Ref` & `Buf`.
    ///
    /// # Note
    /// - The `View` is a type alias, since the classes of the cases have no common fields.
    /// - A case with a value has a getter, & each case has a setter.
    pub(crate) fn gen_variant_forms(
        &self,
        context: &ModuleContext<'_>,
        sections: &mut ModuleSections,
        variant: &Variant,
        type_dec: &TypeDec,
    ) {
        let class: String = self.class_name(variant);
        let mut code: PyCode = PyCode::default();
        code.line(format!("type {class}View = {class} | {class}Ref"));
        self.add_made_class_docs(
            &mut code,
            format!("A `{class}`, or its encoded bytes."),
            type_dec,
        );
        sections.forms.push(code);
        sections.forms.push(self.form_class(
            format!("{class}Ref"),
            &[format!("pp.VariantRef[{class}]")],
            format!("The encoded bytes of a `{class}`, read in place."),
            type_dec,
            |code: &mut PyCode| {
                for case in variant.cases() {
                    let Some(type_tag) = case.type_tag() else {
                        continue;
                    };
                    let returns: PyType = self.optional_ref_type(context, type_tag);
                    code.blank();
                    let name: String = self.case_method(case, "as_");
                    code.method_header(name.as_str(), None, &returns, ":");
                    code.indent();
                    let value: String = format!("self._case({})", case.tag_number());
                    code.annotated("value", &returns, Some(value.as_str()));
                    code.line("return value");
                    code.dedent();
                }
            },
        ));
        sections.forms.push(self.form_class(
            format!("{class}Buf"),
            &[
                format!("pp.VariantBuf[{class}, {class}View]"),
                format!("{class}Ref"),
            ],
            format!("The owned encoded bytes of a `{class}`, whose case is set."),
            type_dec,
            |code: &mut PyCode| {
                for case in variant.cases() {
                    self.add_case_setter(context, code, case);
                }
            },
        ));
    }

    /// Adds the setter of the `case` of a variant to the `code`.
    fn add_case_setter(&self, context: &ModuleContext<'_>, code: &mut PyCode, case: &VariantCase) {
        code.blank();
        let name: String = self.case_method(case, "set_");
        let none: PyType = PyType::name("None");
        let tag: String = case.tag_number().to_string();
        match case.type_tag() {
            Some(type_tag) => {
                let value: PyType = self.view_type(context, type_tag);
                code.method_header(name.as_str(), Some(&value), &none, ":");
                code.indent();
                code.line(format!("self._set_case({tag}, value)"));
            }
            None => {
                code.method_header(name.as_str(), None, &none, ":");
                code.indent();
                code.line(format!("self._set_case({tag}, None)"));
            }
        }
        code.dedent();
    }

    /// Gets the `View` of the type with the `class` & the `fields`: a protocol of their getters.
    fn view_class(&self, class: &str, fields: &[&FormField], type_dec: &TypeDec) -> PyCode {
        self.form_class(
            format!("{class}View"),
            &["typing.Protocol".to_string()],
            format!("The fields of a `{class}`, which any value that encodes as one has. (ex: its `Ref`)"),
            type_dec,
            |code: &mut PyCode| {
                for field in fields {
                    code.blank();
                    code.line("@property");
                    code.method_header(field.attr.as_str(), None, &field.view_type, ": ...");
                }
            },
        )
    }

    /// Adds the getter & the setter of each of the `fields` to the `code`, as members of a protocol.
    fn add_protocol_setters(&self, code: &mut PyCode, fields: &[&FormField]) {
        let none: PyType = PyType::name("None");
        for field in fields {
            code.blank();
            code.line("@property");
            code.method_header(field.attr.as_str(), None, &field.view_type, ": ...");
            code.blank();
            code.line(format!("@{}.setter", field.attr));
            code.method_header(field.attr.as_str(), Some(&field.view_type), &none, ": ...");
        }
    }

    /// Gets the class of a form with the `name`, the `bases` & the `docs`, whose members the
    /// `body` adds.
    ///
    /// # Note
    /// - A form of a deprecated type is deprecated too.
    /// - A form has no slots of its own, but a `View` & a `ViewMut` are protocols, which have none.
    fn form_class<F>(
        &self,
        name: String,
        bases: &[String],
        docs: String,
        type_dec: &TypeDec,
        body: F,
    ) -> PyCode
    where
        F: FnOnce(&mut PyCode),
    {
        let mut code: PyCode = PyCode::default();
        code.class_header(name.as_str(), bases);
        code.indent();
        self.add_made_class_docs(&mut code, docs, type_dec);
        if !bases.iter().any(|base: &String| base == "typing.Protocol") {
            code.blank();
            code.line("__slots__ = ()");
        }
        body(&mut code);
        code.dedent();
        code
    }

    /// Adds the getter of each of the `fields` to the `code`.
    fn add_getters(&self, code: &mut PyCode, fields: &[&FormField]) {
        for field in fields {
            code.blank();
            self.add_getter(code, field);
        }
    }

    /// Adds the getter of the `field` to the `code`.
    fn add_getter(&self, code: &mut PyCode, field: &FormField) {
        code.line("@property");
        code.method_header(field.attr.as_str(), None, &field.ref_type, ":");
        code.indent();
        let value: String = format!("self._get({})", field.index);
        code.annotated("value", &field.ref_type, Some(value.as_str()));
        code.line("return value");
        code.dedent();
    }

    /// Adds the getter & the setter of each of the `fields` to the `code`.
    fn add_setters(&self, code: &mut PyCode, fields: &[&FormField]) {
        for field in fields {
            code.blank();
            self.add_getter(code, field);
            code.blank();
            code.line(format!("@{}.setter", field.attr));
            let none: PyType = PyType::name("None");
            code.method_header(field.attr.as_str(), Some(&field.view_type), &none, ":");
            code.indent();
            code.line(format!("self._set({}, value)", field.index));
            code.dedent();
        }
    }
}
