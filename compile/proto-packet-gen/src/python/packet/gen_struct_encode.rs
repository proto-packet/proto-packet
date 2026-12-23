use crate::python::{FieldPlan, Packed, PyCode, PyExpr, PythonGenerator, SegmentItem, StructPlan};
use crate::{FieldLayout, FieldPresence};

impl PythonGenerator {
    //! Gen Struct Encode

    /// Adds the body of the `encode` method of the struct of the `plan`.
    ///
    /// # Note
    /// - The header is written in order, with the fields in whole bytes between its segments.
    /// - The ends are written as zeros, and set once the tail is written.
    /// - A struct without fields writes no bytes, so its body is `pass` when it has no level check.
    pub(crate) fn gen_struct_encode(&self, code: &mut PyCode, plan: &StructPlan<'_>) {
        if plan.levels.is_counted() {
            code.line("pps.check_encode_level(levels)");
        } else if plan.fields.is_empty() {
            code.line("pass");
            return;
        }
        let is_variable: bool = !plan.layout.is_fixed_size();
        if is_variable {
            code.line("start = len(out)");
        }
        self.gen_encode_bits(code, plan);
        for field in &plan.fields {
            self.gen_packed_local(code, field);
        }
        let mut segments = plan.segments.iter().enumerate().peekable();
        for field in &plan.fields {
            let FieldLayout::Bytes { offset, size } = field.layout else {
                continue;
            };
            while let Some((index, segment)) =
                segments.next_if(|(_, segment)| segment.offset <= offset)
            {
                self.gen_pack_segment(code, plan, index, &segment.items);
            }
            if field.packed.is_none() {
                self.gen_inline_encode(code, field, size);
            }
        }
        for (index, segment) in segments {
            self.gen_pack_segment(code, plan, index, &segment.items);
        }
        self.gen_encode_tail(code, plan);
        if is_variable {
            code.line("pps.check_len(out, start)");
        }
    }

    /// Adds the code that sets the bits of the struct to the local variable `bits`.
    fn gen_encode_bits(&self, code: &mut PyCode, plan: &StructPlan<'_>) {
        if plan.layout.bit_count() == 0 {
            return;
        }
        code.line("bits = 0");
        for field in &plan.fields {
            let value: Option<u128> = match field.layout {
                FieldLayout::Bit { offset, bit } => Some(plan.mask(offset, bit)),
                FieldLayout::Bytes { .. } | FieldLayout::Tail { .. } => None,
            };
            let attr: String = format!("v.{}", field.attr);
            match (field.presence, value) {
                (FieldPresence::Bit { offset, bit }, value) => {
                    code.block(
                        format!("if {attr} is not None:").as_str(),
                        |code: &mut PyCode| {
                            code.line(format!("bits |= {}", plan.mask(offset, bit)));
                            if let Some(value) = value {
                                code.block(format!("if {attr}:").as_str(), |code: &mut PyCode| {
                                    code.line(format!("bits |= {value}"));
                                });
                            }
                        },
                    );
                }
                (_, Some(value)) => {
                    code.block(format!("if {attr}:").as_str(), |code: &mut PyCode| {
                        code.line(format!("bits |= {value}"));
                    });
                }
                (_, None) => {}
            }
        }
    }

    /// Adds the code that sets the raw value of the optional packed `field` to its local variable.
    fn gen_packed_local(&self, code: &mut PyCode, field: &FieldPlan<'_>) {
        let Some(packed) = &field.packed else {
            return;
        };
        if field.presence.is_optional() {
            let attr: String = format!("v.{}", field.attr);
            let value: PyExpr = self.raw_value(packed, attr.as_str());
            let condition: String = format!("{attr} is None");
            code.assign_if(
                field.local().as_str(),
                &PyExpr::atom(packed.zero),
                condition.as_str(),
                &value,
            );
        }
    }

    /// Gets the code of the raw value of the `value` that is `packed`.
    fn raw_value(&self, packed: &Packed, value: &str) -> PyExpr {
        match &packed.raw {
            Some(raw) => PyExpr::call(raw.as_str(), vec![PyExpr::atom(value)]),
            None => PyExpr::atom(value),
        }
    }

    /// Adds the code that packs the segment with the `index` and the `items`.
    fn gen_pack_segment(
        &self,
        code: &mut PyCode,
        plan: &StructPlan<'_>,
        index: usize,
        items: &[SegmentItem],
    ) {
        let mut args: Vec<PyExpr> = Vec::default();
        for item in items {
            match *item {
                SegmentItem::Field(field) => {
                    let field: &FieldPlan<'_> = &plan.fields[field];
                    let packed: &Packed = field.packed.as_ref().expect("the field is packed");
                    if field.presence.is_optional() {
                        args.push(PyExpr::atom(field.local()));
                    } else {
                        args.push(self.raw_value(packed, format!("v.{}", field.attr).as_str()));
                    }
                }
                SegmentItem::Bits(size) if plan.has_bits_bytes() => {
                    args.push(PyExpr::atom(format!("bits.to_bytes({size}, \"little\")")));
                }
                SegmentItem::Bits(_) => args.push(PyExpr::atom("bits")),
                SegmentItem::Ends(count) => {
                    args.extend((0..count).map(|_| PyExpr::atom("0")));
                }
            }
        }
        let pack: PyExpr = PyExpr::call(format!("{}.pack", plan.segment_name(index)), args);
        code.statement("out += ", &pack, "");
    }

    /// Adds the code that encodes the `field` in whole bytes that isn't packed, of the `size`.
    fn gen_inline_encode(&self, code: &mut PyCode, field: &FieldPlan<'_>, size: usize) {
        let attr: String = format!("v.{}", field.attr);
        let encode: PyExpr = self.encode_call(field, attr.as_str());
        match field.presence {
            FieldPresence::Required => code.statement("", &encode, ""),
            _ if size == 0 => {
                code.block(
                    format!("if {attr} is not None:").as_str(),
                    |code: &mut PyCode| {
                        code.statement("", &encode, "");
                    },
                );
            }
            _ => {
                code.block(
                    format!("if {attr} is None:").as_str(),
                    |code: &mut PyCode| {
                        code.line(format!("out += bytes({size})"));
                    },
                );
                code.block("else:", |code: &mut PyCode| code.statement("", &encode, ""));
            }
        }
    }

    /// Gets the code that encodes the value of the `field` at the `attr` with its codec.
    fn encode_call(&self, field: &FieldPlan<'_>, attr: &str) -> PyExpr {
        let value: String = if field.is_some() {
            format!("{attr}.value")
        } else {
            attr.to_string()
        };
        PyExpr::call(
            format!("{}.encode", field.codec),
            vec![
                PyExpr::atom(value),
                PyExpr::atom("out"),
                self.levels_arg(field.is_nested),
            ],
        )
    }

    /// Adds the code that writes the tail and then sets the ends of its entries.
    fn gen_encode_tail(&self, code: &mut PyCode, plan: &StructPlan<'_>) {
        let tail: Vec<&FieldPlan<'_>> = plan
            .fields
            .iter()
            .filter(|field: &&FieldPlan<'_>| matches!(field.layout, FieldLayout::Tail { .. }))
            .collect();
        let ends_count: usize = plan.layout.ends_count();
        if ends_count > 0 {
            let ends: usize = plan.layout.ends_offset();
            if ends == 0 {
                code.line("t = start");
            } else {
                code.line(format!("t = start + {ends}"));
            }
        }
        for (index, field) in tail.iter().enumerate() {
            let attr: String = format!("v.{}", field.attr);
            if field.presence.is_optional() {
                code.block(
                    format!("if {attr} is not None:").as_str(),
                    |code: &mut PyCode| {
                        self.gen_tail_entry(code, field, attr.as_str());
                    },
                );
            } else {
                self.gen_tail_entry(code, field, attr.as_str());
            }
            if index < ends_count {
                code.line(format!("e{index} = len(out) - t"));
            }
        }
        if ends_count > 0 {
            let mut args: Vec<PyExpr> = vec![PyExpr::atom("out"), PyExpr::atom("t")];
            args.extend((0..ends_count).map(|index: usize| PyExpr::atom(format!("e{index}"))));
            let pack: PyExpr = PyExpr::call(format!("{}.pack_into", plan.ends_name()), args);
            code.statement("", &pack, "");
        }
    }

    /// Adds the code that writes the entry of the tail of the `field` at the `attr`.
    fn gen_tail_entry(&self, code: &mut PyCode, field: &FieldPlan<'_>, attr: &str) {
        if field.is_string() {
            code.line(format!("out += pps.str_bytes({attr})"));
        } else if field.codec == "pps.BYTES" {
            code.line(format!("out += {attr}"));
        } else {
            code.statement("", &self.encode_call(field, attr), "");
        }
    }
}
