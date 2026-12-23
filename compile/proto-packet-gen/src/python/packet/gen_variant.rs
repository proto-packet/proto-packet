use crate::TypeLevels;
use crate::python::{ModuleContext, ModuleSections, PyCode, PyExpr, PyType, PythonGenerator};
use proto_packet_tree::{TypeDec, Variant, VariantCase, WithCaseName};

impl PythonGenerator {
    //! Gen Variant

    /// Adds the code of the `variant` to the `sections`.
    ///
    /// # Note
    /// - A variant is a class, and each of its cases is a frozen dataclass that extends it.
    /// - A case has its value as `value`, or no fields when it has none.
    /// - A case the variant doesn't know is its unrecognized case, with its tag and encoded value.
    pub(crate) fn gen_variant(
        &self,
        context: &ModuleContext<'_>,
        sections: &mut ModuleSections,
        variant: &Variant,
        type_dec: &TypeDec,
    ) {
        let class: String = self.class_name(variant);
        let mut code: PyCode = PyCode::default();
        code.block(
            format!("class {class}(pp.Variant):").as_str(),
            |code: &mut PyCode| {
                self.add_type_docs(code, type_dec);
                code.blank();
                code.line("__slots__ = ()");
            },
        );
        sections.classes.push(code);
        for case in variant.cases() {
            sections
                .classes
                .push(self.case_class(context, &class, variant, case));
        }
        let unrecognized: String = self.unrecognized_class_name(variant);
        sections
            .classes
            .push(self.unrecognized_class(&class, &unrecognized));
        self.gen_variant_forms(context, sections, variant, type_dec);
        self.gen_variant_codec(context, sections, variant, &class, &unrecognized);
    }

    /// Adds the codec of the `variant` with the `class` to the `sections`, and defines its cases.
    ///
    /// # Note
    /// - The `unrecognized` class is the class of the unrecognized case.
    fn gen_variant_codec(
        &self,
        context: &ModuleContext<'_>,
        sections: &mut ModuleSections,
        variant: &Variant,
        class: &str,
        unrecognized: &str,
    ) {
        let levels: TypeLevels = context.type_dec_levels(variant);
        let mut args: Vec<PyExpr> = vec![
            PyExpr::atom(class),
            PyExpr::atom(unrecognized),
            PyExpr::atom(format!("{class}Ref")),
        ];
        args.extend(self.codec_level_args(levels));
        sections
            .codecs
            .push((format!("_{class}"), PyExpr::call("pps.VariantCodec", args)));
        let cases: Vec<PyExpr> = variant
            .cases()
            .iter()
            .map(|case: &VariantCase| {
                let mut args: Vec<PyExpr> = vec![
                    PyExpr::atom(format!("\"{}\"", case.case_name())),
                    PyExpr::atom(case.tag_number().to_string()),
                    PyExpr::atom(self.case_class_name(variant, case)),
                ];
                if let Some(type_tag) = case.type_tag() {
                    args.push(self.codec(context, type_tag, levels.is_counted()));
                }
                PyExpr::call("pps.Case", args)
            })
            .collect();
        sections
            .defines
            .push(PyExpr::exploded_call(format!("_{class}.define"), cases));
    }

    /// Gets the class of the `case` of the `variant` with the `class`.
    fn case_class(
        &self,
        context: &ModuleContext<'_>,
        class: &str,
        variant: &Variant,
        case: &VariantCase,
    ) -> PyCode {
        let mut code: PyCode = PyCode::default();
        code.line("@dataclasses.dataclass(frozen=True, slots=True)");
        let header: String = format!("class {}({class}):", self.case_class_name(variant, case));
        code.block(header.as_str(), |code: &mut PyCode| {
            let docs: Vec<String> = self.member_doc_lines(case);
            code.docstring(&docs);
            if let Some(type_tag) = case.type_tag() {
                if !docs.is_empty() {
                    code.blank();
                }
                let annotation: PyType = self.native_type(context, type_tag);
                code.annotated("value", &annotation, None);
            } else if docs.is_empty() {
                code.line("pass");
            }
        });
        code
    }

    /// Gets the class of the unrecognized case of the variant with the `class`.
    fn unrecognized_class(&self, class: &str, unrecognized: &str) -> PyCode {
        let mut code: PyCode = PyCode::default();
        code.line("@dataclasses.dataclass(frozen=True, slots=True)");
        code.block(
            format!("class {unrecognized}({class}):").as_str(),
            |code: &mut PyCode| {
                code.docstring(&[format!(
                    "A case of `{class}` with a tag number it doesn't know."
                )]);
                code.blank();
                code.line("tag: int");
                code.docstring(&["The tag number.".to_string()]);
                code.blank();
                code.line("value: bytes");
                code.docstring(&["The encoded value.".to_string()]);
            },
        );
        code
    }
}
