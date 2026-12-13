use crate::Docs;
use crate::typescript::packet::gen_forms::ClassMode;
use crate::typescript::{FileContext, Form, FormsCode, ScriptCode, ScriptExpr};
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

/// A case of a variant in a type, with its doc comment & its properties.
#[derive(Clone, Eq, PartialEq, Debug)]
struct CaseType {
    /// The doc comment, which is empty when the case has none.
    doc: String,

    /// The key & the type of each property. (ex: `readonly case` & `'Circle'`)
    properties: Vec<(String, String)>,
}

impl CaseType {
    //! Properties

    /// Gets the object of the case on one line. (ex: `{ case: 'Circle'; value: number }`)
    fn single(&self) -> String {
        let properties: Vec<String> = self
            .properties
            .iter()
            .map(|(key, annotation): &(String, String)| format!("{key}: {annotation}"))
            .collect();
        format!("{{ {} }}", properties.join("; "))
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
        let cases: Vec<CaseType> = self.variant_cases(variant, None);
        Self::gen_cases_type(code, name, cases.as_slice());
    }

    /// Gets each case of the `variant`, of the `form` if any.
    ///
    /// # Note
    /// - The properties of a form are read-only, & its value is the form of the native value.
    /// - The cases of a ref have no doc comments, since the view has them.
    fn variant_cases(&mut self, variant: &Variant, form: Option<Form>) -> Vec<CaseType> {
        let readonly: &str = if form.is_some() { "readonly " } else { "" };
        let mut cases: Vec<CaseType> = Vec::default();
        for case in variant.cases() {
            let mut doc: ScriptCode = ScriptCode::default();
            if form != Some(Form::Ref) {
                doc.docs(&Docs::of_member(case));
            }
            let mut properties: Vec<(String, String)> = vec![(
                format!("{readonly}case"),
                format!("'{}'", self.generator().case_name(case)),
            )];
            if let Some(type_tag) = case.type_tag() {
                let value_type: String = match form {
                    Some(form) => self.form_type(type_tag, form),
                    None => self.native_type(type_tag),
                };
                properties.push((format!("{readonly}value"), value_type));
            }
            cases.push(CaseType {
                doc: doc.into(),
                properties,
            });
        }
        cases
    }

    /// Writes the union type with the `name` of the `cases`.
    ///
    /// # Note
    /// - The union is on one line when it fits & no case has a doc.
    fn gen_cases_type(code: &mut ScriptCode, name: &str, cases: &[CaseType]) {
        let line: String = format!("export type {name} = {};", Self::cases_union(cases));
        let has_docs: bool = cases.iter().any(|case: &CaseType| !case.doc.is_empty());
        if !has_docs && code.fits(line.as_str()) {
            code.line(line);
            return;
        }
        code.open(format!("export type {name} ="));
        Self::gen_case_lines(code, cases, ";");
        code.outdent();
    }

    /// Writes the type with the `name` of the `base` class & the `other` type, broken like Prettier.
    ///
    /// # Note
    /// - (ex: `export type ShapeRef = pp.VariantRef<Shape> & ShapeView;`)
    /// - The other type is on the next line when it doesn't fit, & the base too when it doesn't.
    /// - The other type is a union of the `cases` in parentheses when it has them, & broken then.
    fn gen_intersection_type(
        code: &mut ScriptCode,
        name: &str,
        base: &str,
        other: &str,
        cases: Option<&[CaseType]>,
    ) {
        let line: String = format!("export type {name} = {base} & {other};");
        if code.fits(line.as_str()) {
            code.line(line);
            return;
        }
        let head: String = format!("export type {name} = {base} &");
        let is_broken: bool = !code.fits(head.as_str());
        if is_broken {
            code.open(format!("export type {name} ="));
            let line: String = format!("{base} & {other};");
            if code.fits(line.as_str()) {
                code.line(line);
                code.outdent();
                return;
            }
            code.line(format!("{base} &"));
        } else {
            code.line(head);
        }
        code.level_in();
        let line: String = format!("{other};");
        match cases {
            Some(cases) if !code.fits(line.as_str()) => {
                code.open("(");
                Self::gen_case_lines(code, cases, "");
                code.close(");");
            }
            _ => code.line(line),
        }
        code.outdent();
        if is_broken {
            code.outdent();
        }
    }

    /// Gets the union of the `cases` & the unknown case on one line.
    fn cases_union(cases: &[CaseType]) -> String {
        let singles: Vec<String> = cases
            .iter()
            .map(CaseType::single)
            .chain(["pp.UnknownCase".to_string()])
            .collect();
        singles.join(" | ")
    }

    /// Writes each of the `cases` & then the unknown case after `| `, with the `suffix` after the last.
    ///
    /// # Note
    /// - A case is on one line when it fits & has no doc, & else each property is on its own line.
    fn gen_case_lines(code: &mut ScriptCode, cases: &[CaseType], suffix: &str) {
        for case in cases {
            let line: String = format!("| {}", case.single());
            if case.doc.is_empty() && code.fits(line.as_str()) {
                code.line(line);
                continue;
            }
            code.line("| {");
            code.level_in();
            code.level_in();
            code.lines(case.doc.as_str());
            for (key, annotation) in &case.properties {
                code.annotated(format!("{key}: ").as_str(), annotation, ";");
            }
            code.outdent();
            code.line("}");
            code.outdent();
        }
        code.line(format!("| pp.UnknownCase{suffix}"));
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
        self.gen_variant_check(&mut code, members.as_slice());
        self.gen_variant_view_case(&mut code, members.as_slice());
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

    /// Writes the `check` function of a variant with the `members`.
    ///
    /// # Note
    /// - The bytes are checked like `read` checks them, without reading the values.
    /// - A case whose bytes are always valid has no case, like an unknown case.
    fn gen_variant_check(&mut self, code: &mut ScriptCode, members: &[Member]) {
        let mut cases: Vec<(u16, ScriptExpr)> = Vec::default();
        for member in members {
            let check: Option<ScriptExpr> = match member.case.type_tag() {
                Some(type_tag) => match self.fixed_size(type_tag) {
                    Some(size) => {
                        let start: String = format!("r.exact(start + 2, end, {size})");
                        let check: Option<ScriptExpr> =
                            self.check_value(type_tag, start.as_str(), "end");
                        Some(check.unwrap_or_else(|| ScriptExpr::text(start)))
                    }
                    None => self.check_value(type_tag, "start + 2", "end"),
                },
                None => Some(ScriptExpr::text("r.exact(start + 2, end, 0)")),
            };
            if let Some(check) = check {
                cases.push((member.tag, check));
            }
        }
        code.open("check(r, start, end, levels) {");
        code.line("pp.checkLevels(levels);");
        if cases.is_empty() {
            code.line("pp.variantTag(r, start, end);");
        } else {
            code.open("switch (pp.variantTag(r, start, end)) {");
            for (tag, check) in cases {
                code.open(format!("case {tag}:"));
                code.expr("", &check, ";");
                code.line("break;");
                code.outdent();
            }
            code.close("}");
        }
        code.close("},");
    }

    /// Writes the `viewCase` function of a variant with the `members`.
    ///
    /// # Note
    /// - The value of a case is its view, & an unknown case has a view of its bytes.
    fn gen_variant_view_case(&mut self, code: &mut ScriptCode, members: &[Member]) {
        code.open("viewCase(r, start, end) {");
        let unknown: &str = "return pp.unknownCaseView(r, start, end);";
        if members.is_empty() {
            code.line(unknown);
            code.close("},");
            return;
        }
        code.open("switch (r.u16(start)) {");
        for member in members {
            code.open(format!("case {}:", member.tag));
            match member.case.type_tag() {
                Some(type_tag) => {
                    let value: ScriptExpr = self.view_value(type_tag, "r", "start + 2", "end");
                    let properties: [(String, ScriptExpr); 2] = [
                        (
                            "case".to_string(),
                            ScriptExpr::text(format!("'{}'", member.name)),
                        ),
                        ("value".to_string(), value),
                    ];
                    code.object_expr("return ", &properties, ";");
                }
                None => code.line(format!("return {{ case: '{}' }};", member.name)),
            }
            code.outdent();
        }
        code.open("default:");
        code.line(unknown);
        code.outdent();
        code.close("}");
        code.close("},");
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

impl FileContext<'_> {
    //! Variant Forms

    /// Generates the forms of the `variant` with the `name`: its view, its ref & its buf.
    ///
    /// # Note
    /// - The view is a union of read-only cases, which the native value, the ref & the buf have.
    /// - The ref & the buf are a class of the runtime with the case & the value, & a union of cases.
    /// - The value of a ref or a buf is the ref of the value, so a ref narrows by case to it.
    /// - The ref & the buf have the cases of the view when each value is its view.
    pub(crate) fn gen_variant_forms(&mut self, name: &str, variant: &Variant) -> FormsCode {
        let view: String = self.generator().form_name(variant, "View");
        let reference: String = self.generator().form_name(variant, "Ref");
        let buf: String = self.generator().form_name(variant, "Buf");
        let mut types: ScriptCode = ScriptCode::default();
        types.doc(&Self::view_doc(name, "cases"));
        let view_cases: Vec<CaseType> = self.variant_cases(variant, Some(Form::View));
        Self::gen_cases_type(&mut types, view.as_str(), view_cases.as_slice());
        let ref_cases: Vec<CaseType> = self.variant_cases(variant, Some(Form::Ref));
        let is_view: bool = ref_cases.iter().zip(&view_cases).all(
            |(ref_case, view_case): (&CaseType, &CaseType)| {
                ref_case.properties == view_case.properties
            },
        );
        types.blank();
        types.doc(&[format!(
            "A ref of an encoded {{@link {name}}}, with its case & the ref of its value."
        )]);
        let ref_base: String = format!("pp.VariantRef<{name}>");
        if is_view {
            Self::gen_intersection_type(&mut types, &reference, &ref_base, &view, None);
        } else {
            let union: String = format!("({})", Self::cases_union(ref_cases.as_slice()));
            let cases: Option<&[CaseType]> = Some(ref_cases.as_slice());
            Self::gen_intersection_type(&mut types, &reference, &ref_base, &union, cases);
        }
        types.blank();
        types.doc(&[format!(
            "A buf of an encoded {{@link {name}}}, which owns its bytes & is set to a value."
        )]);
        let buf_base: String = format!("pp.VariantBuf<{name}>");
        let cases: &str = if is_view { &view } else { &reference };
        Self::gen_intersection_type(&mut types, &buf, &buf_base, cases, None);
        let classes: [(String, &str); 2] = [(reference, "Ref"), (buf, "Buf")];
        self.gen_forms_code(types.into(), |code: &mut ScriptCode, mode: ClassMode| {
            for (index, (class_name, property)) in classes.iter().enumerate() {
                if index > 0 {
                    code.blank();
                }
                let kind: &str = match *property {
                    "Ref" => "refs",
                    _ => "bufs",
                };
                code.doc(&[format!("The class of the {kind} of {{@link {name}}}.")]);
                let class_type: String = format!("pp.PacketClass<{name}, {class_name}>");
                match mode {
                    ClassMode::Typed => {
                        let head: String = format!("export const {class_name}: ");
                        let value: String = format!("{name}.{property}");
                        code.declare(head.as_str(), class_type.as_str(), value.as_str());
                    }
                    ClassMode::Untyped => {
                        let target: String = format!("export const {class_name} = ");
                        let value: ScriptExpr = ScriptExpr::text(format!("{name}.{property}"));
                        code.assign(target.as_str(), &value, ";");
                    }
                    ClassMode::Declared => {
                        let head: String = format!("export declare const {class_name}: ");
                        code.annotated(head.as_str(), class_type.as_str(), ";");
                    }
                }
            }
        })
    }
}
