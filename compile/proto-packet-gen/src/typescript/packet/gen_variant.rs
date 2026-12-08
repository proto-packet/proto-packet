use crate::Docs;
use crate::typescript::{FileContext, ScriptCode, ScriptExpr};
use proto_packet_tree::{TypeTag, Variant, VariantCase, WithCaseName};

/// A case of a variant, while its code is generated.
struct Member<'a> {
    /// The case.
    case: &'a VariantCase,

    /// The name in the code.
    name: &'a str,

    /// The tag number.
    tag: u16,
}

impl Member<'_> {
    //! Properties

    /// Gets the schema name.
    fn schema_name(&self) -> &str {
        self.case.case_name().value()
    }
}

impl FileContext<'_> {
    //! Variant Types

    /// Writes the type of the `variant` with the `name`.
    ///
    /// # Note
    /// - A case is an object of its name in `case`, & of its value in `value` when it has one.
    /// - An unknown case has a `case` of `null`, with its tag number & its bytes.
    pub(crate) fn gen_variant_type(
        &mut self,
        code: &mut ScriptCode,
        name: &str,
        variant: &Variant,
    ) {
        let mut cases: Vec<(String, Vec<String>)> = Vec::default();
        for case in variant.cases() {
            let mut doc: ScriptCode = ScriptCode::default();
            doc.docs(&Docs::of_member(case));
            let mut properties: Vec<String> =
                vec![format!("case: '{}'", self.generator().case_name(case))];
            if let Some(type_tag) = case.type_tag() {
                properties.push(format!("value: {}", self.native_type(type_tag)));
            }
            cases.push((doc.into(), properties));
        }
        let singles: Vec<String> = cases
            .iter()
            .map(|(_, properties): &(String, Vec<String>)| {
                format!("{{ {} }}", properties.join("; "))
            })
            .chain(["pp.UnknownCase".to_string()])
            .collect();
        let line: String = format!("export type {name} = {};", singles.join(" | "));
        let has_docs: bool = cases
            .iter()
            .any(|(doc, _): &(String, Vec<String>)| !doc.is_empty());
        if !has_docs && code.fits(line.as_str()) {
            code.line(line);
            return;
        }
        code.open(format!("export type {name} ="));
        for ((doc, properties), single) in cases.iter().zip(&singles) {
            let line: String = format!("| {single}");
            if doc.is_empty() && code.fits(line.as_str()) {
                code.line(line);
            } else {
                code.line("| {");
                for line in doc.lines() {
                    code.line(format!("    {line}"));
                }
                for property in properties {
                    code.line(format!("    {property};"));
                }
                code.line("  }");
            }
        }
        code.line("| pp.UnknownCase;");
        code.outdent();
    }
}

impl FileContext<'_> {
    //! Variant Codecs

    /// Generates the codec of the `variant` with the `name`, after the `prefix`.
    ///
    /// # Note
    /// - The cases are their schema names & tags. (ex: `Circle:1`)
    pub(crate) fn gen_variant_codec(
        &mut self,
        prefix: &str,
        name: &str,
        variant: &Variant,
    ) -> String {
        let members: Vec<Member<'_>> = variant
            .cases()
            .iter()
            .map(|case: &VariantCase| Member {
                case,
                name: self.generator().case_name(case),
                tag: case.tag_number().get(),
            })
            .collect();
        let mut code: ScriptCode = ScriptCode::default();
        let is_broken: bool = code.open_declaration(prefix, "pp.variant({");
        let cases: Vec<String> = members
            .iter()
            .map(|member: &Member| format!("'{}:{}'", member.schema_name(), member.tag))
            .collect();
        code.array("cases: ", cases.as_slice(), ",");
        self.gen_variant_write(&mut code, name, members.as_slice());
        self.gen_variant_read(&mut code, members.as_slice());
        self.gen_variant_to_json(&mut code, members.as_slice());
        self.gen_variant_read_case(&mut code, members.as_slice());
        code.close_declaration(is_broken, "});");
        code.into()
    }

    /// Writes the `write` function of a variant with the `name` & the `members`.
    fn gen_variant_write(&mut self, code: &mut ScriptCode, name: &str, members: &[Member]) {
        code.open("write(w, value, levels) {");
        code.line("pp.checkValue(value, levels);");
        if members.is_empty() {
            code.expr("", &Self::write_unknown(name), ";");
            code.close("},");
            return;
        }
        code.open("switch (value.case) {");
        for member in members {
            code.open(format!("case '{}':", member.name));
            code.line(format!("w.u16({});", member.tag));
            if let Some(type_tag) = member.case.type_tag() {
                self.write_value(code, type_tag, "value.value");
            }
            code.line("return;");
            code.outdent();
        }
        code.open("default:");
        code.expr("", &Self::write_unknown(name), ";");
        code.outdent();
        code.close("}");
        code.close("},");
    }

    /// Gets the call that writes an unknown case of the variant with the `name`.
    fn write_unknown(name: &str) -> ScriptExpr {
        ScriptExpr::call(format!("{name}.writeUnknown"), &["w", "value"])
    }

    /// Writes the `read` function of a variant with the `members`.
    ///
    /// # Note
    /// - The value of a fixed-size case is checked to fill the rest of the bytes.
    fn gen_variant_read(&mut self, code: &mut ScriptCode, members: &[Member]) {
        code.open("read(r, start, end, levels) {");
        code.line("pp.checkLevels(levels);");
        code.line("const tag = pp.variantTag(r, start, end);");
        if members.is_empty() {
            code.line("return pp.unknownCase(r, tag, start + 2, end);");
            code.close("},");
            return;
        }
        code.open("switch (tag) {");
        for member in members {
            code.open(format!("case {}:", member.tag));
            match member.case.type_tag() {
                Some(type_tag) => {
                    let value: ScriptExpr = self.read_case(type_tag);
                    let properties: [(String, ScriptExpr); 2] = [
                        (
                            "case".to_string(),
                            ScriptExpr::text(format!("'{}'", member.name)),
                        ),
                        ("value".to_string(), value),
                    ];
                    code.object_expr("return ", &properties, ";");
                }
                None => {
                    code.line("r.exact(start + 2, end, 0);");
                    code.line(format!("return {{ case: '{}' }};", member.name));
                }
            }
            code.outdent();
        }
        code.open("default:");
        code.line("return pp.unknownCase(r, tag, start + 2, end);");
        code.outdent();
        code.close("}");
        code.close("},");
    }

    /// Gets the expression that reads the value of a case of the `type_tag`, after its tag.
    fn read_case(&mut self, type_tag: &TypeTag) -> ScriptExpr {
        match self.fixed_size(type_tag) {
            Some(size) => {
                let start: String = format!("r.exact(start + 2, end, {size})");
                self.read_value(type_tag, start.as_str(), "end")
            }
            None => self.read_value(type_tag, "start + 2", "end"),
        }
    }

    /// Writes the `toJson` function of a variant with the `members`.
    ///
    /// # Note
    /// - A case is an object of its schema name & its value, or only its name when it has none.
    fn gen_variant_to_json(&mut self, code: &mut ScriptCode, members: &[Member]) {
        code.open("toJson(value) {");
        if members.is_empty() {
            code.line("return pp.unknownCaseJson(value);");
            code.close("},");
            return;
        }
        code.open("switch (value.case) {");
        for member in members {
            code.open(format!("case '{}':", member.name));
            let schema_name: &str = member.schema_name();
            match member.case.type_tag() {
                Some(type_tag) => {
                    let codec: String = self.codec(type_tag);
                    let json: ScriptExpr = ScriptExpr::Concat(vec![
                        ScriptExpr::text(format!("'{{\"{schema_name}\":'")),
                        ScriptExpr::call(format!("{codec}.toJson"), &["value.value"]),
                        ScriptExpr::text("'}'"),
                    ]);
                    code.expr("return ", &json, ";");
                }
                None => code.line(format!("return '\"{schema_name}\"';")),
            }
            code.outdent();
        }
        code.open("default:");
        code.line("return pp.unknownCaseJson(value);");
        code.outdent();
        code.close("}");
        code.close("},");
    }

    /// Writes the `readCase` function of a variant with the `members`, which has none if empty.
    fn gen_variant_read_case(&mut self, code: &mut ScriptCode, members: &[Member]) {
        let Some((last, others)) = members.split_last() else {
            return;
        };
        let has_values: bool = members
            .iter()
            .any(|member: &Member| member.case.type_tag().is_some());
        code.open(format!(
            "readCase(tag, value{}) {{",
            if has_values { ", levels" } else { "" }
        ));
        code.open("switch (tag) {");
        for member in others {
            code.open(format!("case {}:", member.tag));
            self.gen_read_case(code, member);
            code.outdent();
        }
        code.open("default:");
        self.gen_read_case(code, last);
        code.outdent();
        code.close("}");
        code.close("},");
    }

    /// Writes the statements that read the case of the `member` from its JSON value.
    fn gen_read_case(&mut self, code: &mut ScriptCode, member: &Member) {
        match member.case.type_tag() {
            Some(type_tag) => {
                let codec: String = self.codec(type_tag);
                let schema_name: String = format!("'{}'", member.schema_name());
                let value: ScriptExpr =
                    ScriptExpr::call("pp.caseValue", &[&codec, &schema_name, "value", "levels"]);
                let properties: [(String, ScriptExpr); 2] = [
                    (
                        "case".to_string(),
                        ScriptExpr::text(format!("'{}'", member.name)),
                    ),
                    ("value".to_string(), value),
                ];
                code.object_expr("return ", &properties, ";");
            }
            None => {
                code.line("pp.emptyCase(value);");
                code.line(format!("return {{ case: '{}' }};", member.name));
            }
        }
    }
}
