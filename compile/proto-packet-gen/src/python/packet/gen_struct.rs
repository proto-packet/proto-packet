use crate::python::{
    FieldPlan, ModuleContext, ModuleSections, PyCode, PyExpr, PyType, PythonGenerator, Segment,
    SegmentItem, StructPlan,
};
use crate::{FieldLayout, FieldPresence};
use proto_packet_tree::{Struct, TypeDec, WithFieldName, WithTypeTag};

impl PythonGenerator {
    //! Gen Struct

    /// Adds the code of the `structure` to the `sections`.
    ///
    /// # Note
    /// - A struct is a frozen dataclass, with a codec class that encodes and decodes it.
    /// - Its forms read and set its encoded bytes, with the places of its fields in its codec.
    pub(crate) fn gen_struct(
        &self,
        context: &ModuleContext<'_>,
        sections: &mut ModuleSections,
        structure: &Struct,
        type_dec: &TypeDec,
    ) {
        let plan: StructPlan<'_> = self.struct_plan(context, sections, structure);
        sections
            .classes
            .push(self.struct_class(context, &plan, type_dec));
        self.gen_struct_forms(context, sections, &plan, type_dec);
        sections.codec_classes.push(self.struct_codec_class(&plan));
        let mut args: Vec<PyExpr> = vec![
            PyExpr::atom(plan.class.as_str()),
            PyExpr::atom(format!("{}Ref", plan.class)),
        ];
        if plan.layout.is_fixed_size() {
            args.push(PyExpr::atom(plan.layout.size().to_string()));
        } else {
            args.push(PyExpr::atom("None"));
            args.push(PyExpr::atom(plan.layout.ends_offset().to_string()));
        }
        args.extend(self.codec_level_args(plan.levels));
        sections.codecs.push((
            format!("_{}", plan.class),
            PyExpr::call(format!("_{}__Codec", plan.class), args),
        ));
        for (index, segment) in plan.segments.iter().enumerate() {
            sections.constants.push((
                plan.segment_name(index),
                self.segment_struct(&plan, segment),
            ));
        }
        if plan.layout.ends_count() > 0 {
            let format: String = format!("\"<{}I\"", plan.layout.ends_count());
            sections.constants.push((
                plan.ends_name(),
                PyExpr::call("struct.Struct", vec![PyExpr::atom(format)]),
            ));
        }
        let fields: Vec<PyExpr> = plan
            .fields
            .iter()
            .map(|field: &FieldPlan<'_>| self.struct_field(field))
            .collect();
        sections.defines.push(PyExpr::exploded_call(
            format!("_{}.define", plan.class),
            fields,
        ));
    }

    /// Gets the class of the struct of the `plan`.
    fn struct_class(
        &self,
        context: &ModuleContext<'_>,
        plan: &StructPlan<'_>,
        type_dec: &TypeDec,
    ) -> PyCode {
        let mut code: PyCode = PyCode::default();
        code.line("@dataclasses.dataclass(frozen=True, slots=True)");
        code.block(
            format!("class {}(pp.Struct):", plan.class).as_str(),
            |code: &mut PyCode| {
                self.add_type_docs(code, type_dec);
                for field in &plan.fields {
                    code.blank();
                    let annotation: PyType = self.native_type(context, field.field.type_tag());
                    code.annotated(field.attr.as_str(), &annotation, None);
                    self.add_member_docs(code, field.field);
                }
            },
        );
        code
    }

    /// Gets the code that creates the `struct.Struct` of the `segment`.
    fn segment_struct(&self, plan: &StructPlan<'_>, segment: &Segment) -> PyExpr {
        let codes: String = segment
            .items
            .iter()
            .map(|item: &SegmentItem| item.code(plan))
            .collect::<Vec<String>>()
            .concat();
        PyExpr::call("struct.Struct", vec![PyExpr::atom(format!("\"<{codes}\""))])
    }

    /// Gets the code that creates the field descriptor of the `field`.
    ///
    /// # Note
    /// - A bit is from the start of the struct. (ex: bit 2 of the byte at 4 is `34`)
    fn struct_field(&self, field: &FieldPlan<'_>) -> PyExpr {
        let mut args: Vec<PyExpr> = vec![
            PyExpr::atom(format!("\"{}\"", field.field.field_name())),
            PyExpr::atom(format!("\"{}\"", field.attr)),
            PyExpr::atom(field.codec.as_str()),
        ];
        if field.field.is_optional() {
            args.push(PyExpr::atom("optional=True"));
        }
        if field.is_some() {
            args.push(PyExpr::atom("some=True"));
        }
        args.push(PyExpr::atom(match field.layout {
            FieldLayout::Bytes { offset, .. } => format!("at={offset}"),
            FieldLayout::Bit { offset, bit } => format!("bit={}", offset * 8 + usize::from(bit)),
            FieldLayout::Tail { index, .. } => format!("entry={index}"),
        }));
        if let FieldPresence::Bit { offset, bit } = field.presence {
            args.push(PyExpr::atom(format!(
                "flag={}",
                offset * 8 + usize::from(bit)
            )));
        }
        PyExpr::call("pps.Field", args)
    }

    /// Gets the codec class of the struct of the `plan`, with its `decode` and `encode` methods.
    fn struct_codec_class(&self, plan: &StructPlan<'_>) -> PyCode {
        let mut code: PyCode = PyCode::default();
        let base: String = format!("pps.StructCodec[{}]", plan.class);
        code.header(
            format!("class _{}__Codec", plan.class).as_str(),
            &[base],
            ":",
        );
        code.indent();
        code.line("__slots__ = ()");
        code.blank();
        self.decode_header(&mut code, plan.class.as_str());
        code.indent();
        self.gen_struct_decode(&mut code, plan);
        code.dedent();
        code.blank();
        self.encode_header(&mut code, "encode", plan.class.as_str());
        code.indent();
        self.gen_struct_encode(&mut code, plan);
        code.dedent();
        code.dedent();
        code
    }
}
