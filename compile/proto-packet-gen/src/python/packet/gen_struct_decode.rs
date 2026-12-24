use crate::python::{FieldPlan, Packed, PyCode, PyExpr, PythonGenerator, SegmentItem, StructPlan};
use crate::{FieldLayout, FieldPresence};

impl PythonGenerator {
    //! Gen Struct Decode

    /// Adds the body of the `decode` method of the struct of the `plan`.
    ///
    /// # Note
    /// - The segments are unpacked into local variables, and then the fields are made from them.
    pub(crate) fn gen_struct_decode(&self, code: &mut PyCode, plan: &StructPlan<'_>) {
        if plan.levels.is_counted() {
            code.line("pps.check_level(levels)");
        }
        let size: usize = plan.layout.size();
        if plan.layout.is_fixed_size() {
            code.line(format!("pps.check_size(s, e, {size})"));
        } else {
            code.line(format!("pps.check_header(s, e, {size})"));
        }
        for (index, segment) in plan.segments.iter().enumerate() {
            let targets: Vec<String> = segment
                .items
                .iter()
                .flat_map(|item: &SegmentItem| self.unpack_targets(plan, *item))
                .collect();
            let unpack: PyExpr = PyExpr::call(
                format!("{}.unpack_from", plan.segment_name(index)),
                vec![PyExpr::atom("b"), PyExpr::atom(plan.at(segment.offset))],
            );
            code.assign_each(&targets, &unpack);
        }
        self.gen_bits_check(code, plan);
        if plan.layout.ends_count() > 0 {
            let ends: Vec<PyExpr> = (0..plan.layout.ends_count())
                .map(|index: usize| PyExpr::atom(format!("e{index}")))
                .collect();
            let ends: PyExpr = match ends.as_slice() {
                [end] => PyExpr::atom(format!("({},)", end.flat())),
                _ => PyExpr::call("", ends),
            };
            let tail: PyExpr = PyExpr::call(
                "pps.tail",
                vec![
                    PyExpr::atom(plan.at(plan.layout.ends_offset())),
                    PyExpr::atom("e"),
                    ends,
                ],
            );
            code.assign("p", &tail);
        }
        for field in &plan.fields {
            if let (Some(check), FieldLayout::Bytes { offset, .. }) = (
                field
                    .packed
                    .as_ref()
                    .and_then(|packed: &Packed| packed.float_check),
                field.layout,
            ) {
                let local: String = field.local();
                let presence: Option<String> = match field.presence {
                    FieldPresence::Bit { offset: p, bit } => {
                        Some(format!("bits & {}", plan.mask(p, bit)))
                    }
                    _ => None,
                };
                let is_unusual: [String; 2] =
                    [format!("{local} == 0.0"), format!("{local} != {local}")];
                code.if_any(presence.as_deref(), &is_unusual);
                code.indent();
                code.line(format!("{local} = {check}(b, {})", plan.at(offset)));
                code.dedent();
            }
        }
        let args: Vec<PyExpr> = plan
            .fields
            .iter()
            .map(|field: &FieldPlan<'_>| self.decoded_field(code, plan, field))
            .collect();
        code.statement("return ", &PyExpr::call(plan.class.as_str(), args), "");
    }

    /// Gets the local variables a segment `item` is unpacked into.
    fn unpack_targets(&self, plan: &StructPlan<'_>, item: SegmentItem) -> Vec<String> {
        match item {
            SegmentItem::Field(index) => vec![plan.fields[index].local()],
            SegmentItem::Bits(_) if plan.has_bits_bytes() => vec!["bits_".to_string()],
            SegmentItem::Bits(_) => vec!["bits".to_string()],
            SegmentItem::Ends(count) => {
                (0..count).map(|index: usize| format!("e{index}")).collect()
            }
        }
    }

    /// Adds the check that no bit of the struct is set but not used.
    fn gen_bits_check(&self, code: &mut PyCode, plan: &StructPlan<'_>) {
        if plan.has_bits_bytes() {
            code.line("bits = int.from_bytes(bits_, \"little\")");
        }
        let bit_count: usize = plan.layout.bit_count();
        if !bit_count.is_multiple_of(8) {
            code.block(
                format!("if bits >> {bit_count}:").as_str(),
                |code: &mut PyCode| {
                    code.line("pps.invalid_bits()");
                },
            );
        }
    }

    /// Gets the code of the decoded value of the `field`.
    ///
    /// # Note
    /// - A value that needs a condition is set to its local variable first, which is the code.
    fn decoded_field(
        &self,
        code: &mut PyCode,
        plan: &StructPlan<'_>,
        field: &FieldPlan<'_>,
    ) -> PyExpr {
        let local: String = field.local();
        match (field.layout, field.presence) {
            (FieldLayout::Bit { offset, bit }, presence) => {
                let mask: u128 = plan.mask(offset, bit);
                match presence {
                    FieldPresence::Bit { offset, bit } => PyExpr::call(
                        "pps.bit",
                        vec![
                            PyExpr::atom("bits"),
                            PyExpr::atom(plan.mask(offset, bit).to_string()),
                            PyExpr::atom(mask.to_string()),
                        ],
                    ),
                    _ => PyExpr::atom(format!("bits & {mask} != 0")),
                }
            }
            (FieldLayout::Bytes { offset, size }, presence) => {
                let value: PyExpr = match &field.packed {
                    Some(packed) => match &packed.of {
                        Some(of) => PyExpr::call(of.as_str(), vec![PyExpr::atom(local.as_str())]),
                        None => PyExpr::atom(local.as_str()),
                    },
                    None => self.some(
                        field,
                        self.decode_call(field, plan.at(offset), plan.at(offset + size)),
                    ),
                };
                match presence {
                    FieldPresence::Required => value,
                    FieldPresence::Bit { offset: o, bit } => {
                        let zeros: PyExpr = PyExpr::call(
                            "pps.zeros",
                            vec![
                                PyExpr::atom("b"),
                                PyExpr::atom(plan.at(offset)),
                                PyExpr::atom(plan.at(offset + size)),
                            ],
                        );
                        let condition: String = format!("bits & {}", plan.mask(o, bit));
                        code.assign_if(local.as_str(), &value, condition.as_str(), &zeros);
                        PyExpr::atom(local)
                    }
                    FieldPresence::Zero => {
                        code.assign_if(
                            local.as_str(),
                            &value,
                            local.as_str(),
                            &PyExpr::atom("None"),
                        );
                        PyExpr::atom(local)
                    }
                    FieldPresence::Empty => unreachable!("an empty field is in the tail"),
                }
            }
            (FieldLayout::Tail { index, .. }, presence) => {
                let (start, end): (String, String) = plan.entry(index);
                let value: PyExpr =
                    self.some(field, self.tail_decode(field, start.as_str(), end.as_str()));
                match presence {
                    FieldPresence::Required => value,
                    FieldPresence::Bit { offset, bit } => {
                        let empty: PyExpr = PyExpr::call(
                            "pps.empty",
                            vec![PyExpr::atom(start.as_str()), PyExpr::atom(end.as_str())],
                        );
                        let condition: String = format!("bits & {}", plan.mask(offset, bit));
                        code.assign_if(local.as_str(), &value, condition.as_str(), &empty);
                        PyExpr::atom(local)
                    }
                    FieldPresence::Empty => {
                        let condition: String = format!("{start} == {end}");
                        code.assign_if(
                            local.as_str(),
                            &PyExpr::atom("None"),
                            condition.as_str(),
                            &value,
                        );
                        PyExpr::atom(local)
                    }
                    FieldPresence::Zero => unreachable!("a zero field is in whole bytes"),
                }
            }
        }
    }

    /// Gets the code that decodes the entry of the tail of the `field` from `start` to `end`.
    fn tail_decode(&self, field: &FieldPlan<'_>, start: &str, end: &str) -> PyExpr {
        if field.is_string() {
            PyExpr::call(
                "pps.to_str",
                vec![PyExpr::atom("b"), PyExpr::atom(start), PyExpr::atom(end)],
            )
        } else if field.codec == "pps.BYTES" {
            PyExpr::atom(self.slice("b", start, end))
        } else {
            self.decode_call(field, start.to_string(), end.to_string())
        }
    }

    /// Gets the code that decodes a value of the `field` from `start` to `end` with its codec.
    pub(crate) fn decode_call(&self, field: &FieldPlan<'_>, start: String, end: String) -> PyExpr {
        PyExpr::call(
            format!("{}.decode", field.codec),
            vec![
                PyExpr::atom("b"),
                PyExpr::atom(start),
                PyExpr::atom(end),
                self.levels_arg(field.is_nested),
            ],
        )
    }

    /// Gets the `value` of the `field` in a `pp.Some` if its base type is optional.
    fn some(&self, field: &FieldPlan<'_>, value: PyExpr) -> PyExpr {
        if field.is_some() {
            PyExpr::call("pp.Some", vec![value])
        } else {
            value
        }
    }

    /// Gets the code of the slice of the `bytes` from `start` to `end`. (ex: `b[p[0] : p[1]]`)
    ///
    /// # Note
    /// - The colon has spaces around it unless both ends are names, as `ruff format` writes it.
    pub(crate) fn slice(&self, bytes: &str, start: &str, end: &str) -> String {
        let is_name = |text: &str| {
            text.chars()
                .all(|c: char| c.is_ascii_alphanumeric() || c == '_')
        };
        if is_name(start) && is_name(end) {
            format!("{bytes}[{start}:{end}]")
        } else {
            format!("{bytes}[{start} : {end}]")
        }
    }
}
