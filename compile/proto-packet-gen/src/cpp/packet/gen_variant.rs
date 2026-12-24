use crate::cpp::{
    Check, CodecLevels, CppGenerator, FormsCode, FunctionDef, Indented, LambdaCall, ProjectContext,
    Specialization, TypeCode, VariantIncludes, VariantStruct,
};
use code_gen::cpp::{
    Access, Class, Constructor, Field, SwitchCase, SwitchStatement, WithAccess, WithComments,
};
use code_gen::{Block, Statement, WithStatements};
use proto_packet_tree::{QualifiedNameRef, TypeDec, TypeTag, Variant, VariantCase, WithCaseName};

/// A case of a variant, with what its code needs.
pub(super) struct VariantMember<'a> {
    /// The C++ identifier, which is the name of its struct.
    pub(super) ident: String,

    /// The name in the schema, which is its name in JSON.
    pub(super) name: &'a str,

    /// The tag number.
    pub(super) tag: u16,

    /// The codec of its value, or `None` for a case without a value.
    pub(super) codec: Option<String>,

    /// The codec of its value in the namespace of the type, or `None` for a case without a value.
    pub(super) form_codec: Option<String>,

    /// The case.
    pub(super) case: &'a VariantCase,
}

impl CppGenerator {
    //! Variants

    /// Generates the code of the `variant` with the linked `name`.
    pub(crate) fn gen_variant(
        &self,
        cx: &ProjectContext,
        name: QualifiedNameRef<'_>,
        type_dec: &TypeDec,
        variant: &Variant,
    ) -> TypeCode {
        let cpp_name: &str = cx.type_cpp_name(name);
        let cpp_type: String = self.qualified_name(cx, name);
        let members: Vec<VariantMember<'_>> = self
            .alternative_cases(cx, name, variant)
            .into_iter()
            .map(|case: &VariantCase| VariantMember {
                ident: self.case_ident(case),
                name: case.case_name().value(),
                tag: case.tag_number().get(),
                codec: case
                    .type_tag()
                    .map(|type_tag: &TypeTag| self.member_codec(cx, type_tag, case.is_boxed())),
                form_codec: case.type_tag().map(|type_tag: &TypeTag| {
                    self.scoped_member_codec(cx, type_tag, case.is_boxed(), Self::CODEC_SCOPE)
                }),
                case,
            })
            .collect();
        let has_builder: bool = !cx.is_self_built(name);
        let mut native: Vec<Box<dyn Statement>> = vec![Box::new(
            self.variant_struct(cx, name, type_dec, variant, &members),
        )];
        native.extend(self.operator_decs(cpp_name, true));
        let mut tags: Vec<u16> = members
            .iter()
            .map(|member: &VariantMember| member.tag)
            .collect();
        tags.sort_unstable();
        let codec: Specialization = Specialization::new(format!("Type<{cpp_type}>"))
            .with_comment(format!(" The codec of `{cpp_name}`."))
            .with_base("VariantTraits")
            .with_body(self.codec_body(cx, name, Some(&tags), false, has_builder));
        let operators: Vec<Box<dyn Statement>> = vec![
            Box::new(self.equal_operator(cpp_name, self.variant_equal(&members))),
            Box::new(self.compare_operator(cpp_name, self.compare_by_bytes(cpp_type.as_str()))),
        ];
        let levels: CodecLevels = self.codec_levels(cx, name);
        let mut functions: Vec<FunctionDef> = vec![
            self.codec_function(
                &cpp_type,
                "measure",
                levels,
                self.variant_measure(&members, levels),
            ),
            self.codec_function(&cpp_type, "write", levels, self.variant_write(&members)),
            self.codec_function(
                &cpp_type,
                "read",
                levels,
                self.variant_read(&members, levels),
            ),
            self.codec_function(
                &cpp_type,
                "write_json",
                levels,
                self.variant_write_json(&members),
            ),
            self.codec_function(
                &cpp_type,
                "read_json",
                levels,
                self.variant_read_json(&members, levels),
            ),
            self.validate_function(
                &cpp_type,
                "validate",
                levels,
                self.variant_validate(&members, levels),
            ),
            self.compare_function(&cpp_type, self.variant_compare(&members)),
        ];
        if has_builder {
            functions.push(self.builder_function(
                &cpp_type,
                "measure",
                levels,
                self.variant_builder_measure(&members, levels),
            ));
            functions.push(self.builder_function(
                &cpp_type,
                "write",
                levels,
                self.variant_builder_write(&members),
            ));
        }
        let functions: Vec<Box<dyn Statement>> = functions
            .into_iter()
            .map(|function: FunctionDef| Box::new(function) as Box<dyn Statement>)
            .collect();
        let forms: FormsCode = self.variant_forms(cx, name, variant, &members, has_builder);
        TypeCode {
            native: self.spaced(native),
            codec,
            operators: self.spaced(operators),
            functions: self.spaced(functions),
            forms: self.spaced(forms.classes),
            form_functions: self.spaced(forms.definitions),
        }
    }

    /// Gets the cases of the `variant` with the linked `name`, in the order of the alternatives.
    ///
    /// # Note
    /// - The default case is first, so a `std::variant` creates it without an initializer.
    /// - An initializer needs the types of every case to be complete, which they can't all be.
    /// - The other cases follow in the order of the schema.
    pub(crate) fn alternative_cases<'a>(
        &self,
        cx: &ProjectContext,
        name: QualifiedNameRef<'_>,
        variant: &'a Variant,
    ) -> Vec<&'a VariantCase> {
        let cases: &[VariantCase] = variant.cases();
        let first: Option<usize> = cx.default_case(name);
        first
            .map(|index: usize| &cases[index])
            .into_iter()
            .chain(
                cases
                    .iter()
                    .enumerate()
                    .filter(|(index, _): &(usize, &VariantCase)| Some(*index) != first)
                    .map(|(_, case): (usize, &VariantCase)| case),
            )
            .collect()
    }

    /// Gets the C++ struct of the `variant`, with a struct for each case.
    ///
    /// # Note
    /// - The case is a `std::variant` of the structs, and the case the variant doesn't know.
    /// - The structs are in the order of the schema, and the alternatives have the default case
    ///   first.
    fn variant_struct(
        &self,
        cx: &ProjectContext,
        name: QualifiedNameRef<'_>,
        type_dec: &TypeDec,
        variant: &Variant,
        members: &[VariantMember<'_>],
    ) -> VariantStruct {
        let default_case: Option<usize> = cx.default_case(name);
        let is_constructed: bool = self.has_case_constructor(cx, name);
        let cases: Vec<Class> = variant
            .cases()
            .iter()
            .enumerate()
            .map(|(index, case): (usize, &VariantCase)| {
                let is_default: bool = Some(index) == default_case;
                self.case_class(cx, case, is_default, is_default && is_constructed)
            })
            .collect();
        let mut alternatives: Vec<&str> = members
            .iter()
            .map(|member: &VariantMember<'_>| member.ident.as_str())
            .collect();
        alternatives.push("proto_packet::UnknownCase");
        let mut member: Field = Field::from((
            "value",
            format!("std::variant<{}>", alternatives.join(", ")),
        ))
        .with_access(Access::Public)
        .with_comment(" The case, with the default case first.");
        if let Some(value) = self.variant_initializer(cx, name, variant) {
            member.set_default_value(value);
        }
        let name: String = self.deprecated_name(Self::LANGUAGE.type_name(type_dec), type_dec);
        VariantStruct::new(name, cases, member).with_comments(self.type_docs(type_dec))
    }

    /// Gets the initializer of the value of the `variant` with the linked `name`, if it has one.
    ///
    /// # Note
    /// - A default value has the default case, which is the first alternative.
    /// - It is given when its struct has a default value, which Clang with libstdc++ needs.
    /// - It isn't when a case leads back to the variant, since the types can't all be complete.
    /// - Then the struct of the default case has a constructor. (see `has_case_constructor`)
    /// - A variant without a default case is a case it doesn't know.
    /// - The initializer needs the types the cases hold to be complete. (see `variant_includes`)
    pub(crate) fn variant_initializer(
        &self,
        cx: &ProjectContext,
        name: QualifiedNameRef<'_>,
        variant: &Variant,
    ) -> Option<String> {
        let cases: &[VariantCase] = variant.cases();
        match cx.default_case(name) {
            Some(index)
                if !self.has_case_constructor(cx, name)
                    && self.case_default_value(cx, &cases[index], true).is_some() =>
            {
                Some(format!("{}{{}}", self.case_ident(&cases[index])))
            }
            Some(_) => None,
            None if !cases.is_empty() => Some("proto_packet::UnknownCase{}".to_string()),
            None => None,
        }
    }

    /// Checks if the struct of the default case of the variant with the linked `name` has a constructor.
    ///
    /// # Note
    /// - The constructor sets the default value of the case, when it isn't zeros.
    /// - It is when a case leads back to the variant, so the variant can't have an initializer.
    /// - Clang with libstdc++ checks if the first alternative has a default constructor too soon.
    /// - It is too soon for a default value of a member, but not for a declared constructor.
    /// - So the variant creates the default case without an initializer.
    fn has_case_constructor(&self, cx: &ProjectContext, name: QualifiedNameRef<'_>) -> bool {
        !cx.variant_includes(name)
            .is_none_or(VariantIncludes::is_complete)
    }

    /// Gets the default value of the value in the struct of the `case`, if it has one. (ex: `{}`)
    ///
    /// # Note
    /// - The default case has none when it is zeros, so the variant value-initializes it.
    /// - Clang with libstdc++ can't create a variant whose first alternative has a default value.
    /// - So that variant has an initializer, or the struct has a constructor.
    fn case_default_value(
        &self,
        cx: &ProjectContext,
        case: &VariantCase,
        is_default: bool,
    ) -> Option<String> {
        let type_tag: &TypeTag = case.type_tag()?;
        self.default_value(cx, type_tag, case.is_boxed())
            .filter(|value: &String| !is_default || value != "{}")
    }

    /// Gets the C++ struct of the `case`, which holds its value.
    ///
    /// # Note
    /// - The case is the default case if `is_default`.
    /// - A constructor sets the default value if `is_constructed`. (see `has_case_constructor`)
    fn case_class(
        &self,
        cx: &ProjectContext,
        case: &VariantCase,
        is_default: bool,
        is_constructed: bool,
    ) -> Class {
        let ident: String = self.case_ident(case);
        let mut class: Class = Class::from(self.deprecated_name(&ident, case)).with_struct(true);
        for comment in self.member_docs(case) {
            class.add_comment(comment);
        }
        if let Some(type_tag) = case.type_tag() {
            let member_type: String = self.member_type(cx, type_tag, case.is_boxed());
            let mut member: Field = Field::from(("value", member_type)).with_access(Access::Public);
            match self.case_default_value(cx, case, is_default) {
                Some(value) if is_constructed => {
                    class.add_constructor(
                        Constructor::from(ident)
                            .with_access(Access::Public)
                            .with_comment(" Creates the case with the default value.")
                            .with_initializer("value", value),
                    );
                    member.add_comment(
                        " NOLINTNEXTLINE(modernize-use-default-member-init): \
                         Clang with libstdc++ needs the constructor.",
                    );
                }
                Some(value) => member.set_default_value(value),
                None => {}
            }
            class.add_field(member);
        }
        class
    }

    /// Gets the body of the `==` operator of a variant with the `members`.
    fn variant_equal(&self, members: &[VariantMember<'_>]) -> Block {
        if members.is_empty() {
            return Block::default().with_semi("return a.value == b.value");
        }
        let mut switch: SwitchStatement = SwitchStatement::from("a.value.index()");
        for (index, member) in members.iter().enumerate() {
            if member.codec.is_some() {
                switch.add_switch_case(
                    SwitchCase::from(index.to_string())
                        .with_semi(format!(
                            "return proto_packet::equal(std::get<{index}>(a.value).value, \
                             std::get<{index}>(b.value).value)"
                        ))
                        .with_break(false),
                );
            }
        }
        let unknown: usize = members.len();
        let unknown_case: SwitchCase = self
            .unknown_switch_case(members)
            .with_semi(format!(
                "return std::get<{unknown}>(a.value) == std::get<{unknown}>(b.value)"
            ))
            .with_break(false);
        switch.add_switch_case(unknown_case);
        if self.has_empty_cases(members) {
            switch.add_switch_case(
                SwitchCase::default()
                    .with_semi("return true")
                    .with_break(false),
            );
        }
        Block::default()
            .with_literal("if (a.value.index() != b.value.index()) {")
            .with_semi("    return false")
            .with_literal("}")
            .with_statement(switch)
    }
}

impl CppGenerator {
    //! Variant Codec Functions

    /// Gets the body of the `measure` function of a variant.
    ///
    /// # Note
    /// - A variant is the tag number of its case, then its value.
    fn variant_measure(&self, members: &[VariantMember<'_>], levels: CodecLevels) -> Block {
        let mut switch: SwitchStatement = SwitchStatement::from("value.value.index()");
        for (index, member) in members.iter().enumerate() {
            if let Some(codec) = &member.codec {
                let value: String = format!("std::get<{index}>(value.value).value");
                switch.add_switch_case(SwitchCase::from(index.to_string()).with_statement(
                    Check::new(self.measure_call(codec, &value, "total", false, levels)),
                ));
            }
        }
        let unknown: Block = Block::default().with_statement(Check::new(format!(
            "measure_unknown_case(std::get<{}>(value.value), tags, total)",
            members.len()
        )));
        let cases: Block = if self.has_empty_cases(members) {
            let unknown_case: SwitchCase = SwitchCase::from(members.len().to_string());
            switch.add_switch_case(unknown_case.with_statement(unknown));
            switch.add_switch_case(SwitchCase::default());
            Block::default().with_statement(switch)
        } else {
            self.with_default(switch, unknown, true)
        };
        levels
            .enter()
            .with_semi("std::size_t total = 2")
            .with_statement(cases)
            .with_statement(Check::new("check_size(total)"))
            .with_semi("len += total")
            .with_semi("return Error::None")
    }

    /// Gets the `switch` with the `default` statements as its last case.
    ///
    /// # Note
    /// - Only the statements are written when the switch has no cases, since MSVC warns about it.
    fn with_default(&self, mut switch: SwitchStatement, default: Block, has_break: bool) -> Block {
        if switch.switch_cases().is_empty() {
            return default;
        }
        let default_case: SwitchCase = SwitchCase::default().with_statement(default);
        switch.add_switch_case(default_case.with_break(has_break));
        Block::default().with_statement(switch)
    }

    /// Checks if one of the `members` is a case without a value.
    fn has_empty_cases(&self, members: &[VariantMember<'_>]) -> bool {
        members
            .iter()
            .any(|member: &VariantMember<'_>| member.codec.is_none())
    }

    /// Gets the switch case of the index of the unknown case of a variant of the `members`.
    ///
    /// # Note
    /// - It is the default case, unless the cases without a value share the default case.
    /// - The cases without a value share a case, since a check of them does the same for each.
    fn unknown_switch_case(&self, members: &[VariantMember<'_>]) -> SwitchCase {
        if self.has_empty_cases(members) {
            SwitchCase::from(members.len().to_string())
        } else {
            SwitchCase::default()
        }
    }

    /// Gets the body of the `compare` function of a variant.
    ///
    /// # Note
    /// - The variants are compared by their tag numbers and then by their values, as in Rust.
    /// - A case without a value has no bytes to compare.
    fn variant_compare(&self, members: &[VariantMember<'_>]) -> Block {
        let cases: Vec<(String, String)> = members
            .iter()
            .enumerate()
            .filter_map(|(index, member): (usize, &VariantMember<'_>)| {
                member.codec.as_ref().map(|codec: &String| {
                    (
                        index.to_string(),
                        format!(
                            "return compare_value<{codec}>(std::get<{index}>(a.value).value, \
                             std::get<{index}>(b.value).value)"
                        ),
                    )
                })
            })
            .collect();
        let tags: Vec<String> = members
            .iter()
            .map(|member: &VariantMember<'_>| member.tag.to_string())
            .collect();
        let compare: Block =
            self.merged_switch("index", cases, "return std::strong_ordering::equal");
        Block::default().with_statement(
            LambdaCall::new(
                format!(
                    "return compare_variants<{}>({{{}}}, a.value, b.value, ",
                    tags.len(),
                    tags.join(", ")
                ),
                compare,
            )
            .with_param("std::size_t", "index"),
        )
    }

    /// Gets the body of the `write` function of a variant.
    fn variant_write(&self, members: &[VariantMember<'_>]) -> Block {
        let mut switch: SwitchStatement = SwitchStatement::from("value.value.index()");
        for (index, member) in members.iter().enumerate() {
            let tag: String = format!("write_tag(out, {})", member.tag);
            let result: String = match &member.codec {
                Some(codec) => {
                    format!("return {codec}::write(std::get<{index}>(value.value).value, {tag})")
                }
                None => format!("return {tag}"),
            };
            switch.add_switch_case(
                SwitchCase::from(index.to_string())
                    .with_semi(result)
                    .with_break(false),
            );
        }
        let unknown: Block = Block::default().with_semi(format!(
            "return write_unknown_case(std::get<{}>(value.value), out)",
            members.len()
        ));
        self.with_default(switch, unknown, false)
    }

    /// Gets the body of the `read` function of a variant.
    ///
    /// # Note
    /// - A case with a tag the variant doesn't know is kept.
    fn variant_read(&self, members: &[VariantMember<'_>], levels: CodecLevels) -> Block {
        let mut switch: SwitchStatement = SwitchStatement::from("tag");
        for (index, member) in members.iter().enumerate() {
            let mut case: SwitchCase = SwitchCase::from(member.tag.to_string()).with_break(false);
            match &member.codec {
                Some(codec) => case.add_semi(format!(
                    "return read_value<{codec}>(rest, value.value.emplace<{index}>().value{})",
                    levels.arg()
                )),
                None => {
                    case.add_semi(format!("value.value.emplace<{index}>()"));
                    case.add_semi("return read_empty_case(rest)");
                }
            }
            switch.add_switch_case(case);
        }
        let unknown: Block = Block::default().with_semi(format!(
            "return read_unknown_case(tag, rest, value.value.emplace<{}>())",
            members.len()
        ));
        levels
            .enter()
            .with_semi("std::uint16_t tag = 0")
            .with_statement(Check::new("read_tag(bytes, tag)"))
            .with_semi("const Bytes rest = bytes.subspan(2)")
            .with_statement(self.with_default(switch, unknown, false))
    }

    /// Gets the body of the `validate` function of a variant.
    ///
    /// # Note
    /// - A case with a tag the variant doesn't know can have any bytes, but its tag can't be 0.
    fn variant_validate(&self, members: &[VariantMember<'_>], levels: CodecLevels) -> Block {
        let cases: Vec<(String, String)> = members
            .iter()
            .map(|member: &VariantMember<'_>| {
                let statement: String = match &member.codec {
                    Some(codec) => {
                        format!("return check_value<{codec}>(rest{})", levels.arg())
                    }
                    None => "return read_empty_case(rest)".to_string(),
                };
                (member.tag.to_string(), statement)
            })
            .collect();
        let mut block: Block = levels
            .enter()
            .with_semi("std::uint16_t tag = 0")
            .with_statement(Check::new("read_tag(bytes, tag)"));
        if !members.is_empty() {
            block.add_semi("const Bytes rest = bytes.subspan(2)");
        }
        block.with_statement(self.merged_switch("tag", cases, "return check_unknown_case(tag)"))
    }

    /// Gets the body of the `measure` function of the builder of a variant.
    ///
    /// # Note
    /// - A builder has a case the variant has, so a case without a value is only its tag.
    fn variant_builder_measure(&self, members: &[VariantMember<'_>], levels: CodecLevels) -> Block {
        let block: Block = levels.enter();
        if !members
            .iter()
            .any(|member: &VariantMember<'_>| member.codec.is_some())
        {
            return block.with_semi("len += 2").with_semi("return Error::None");
        }
        let mut switch: SwitchStatement = SwitchStatement::from("value.value.index()");
        for (index, member) in members.iter().enumerate() {
            if let Some(codec) = &member.codec {
                let value: String = format!("std::get<{index}>(value.value).value");
                switch.add_switch_case(SwitchCase::from(index.to_string()).with_statement(
                    Check::new(self.measure_call(codec, &value, "total", true, levels)),
                ));
            }
        }
        switch.add_switch_case(SwitchCase::default());
        block
            .with_semi("std::size_t total = 2")
            .with_statement(switch)
            .with_statement(Check::new("check_size(total)"))
            .with_semi("len += total")
            .with_semi("return Error::None")
    }

    /// Gets the body of the `write` function of the builder of a variant.
    ///
    /// # Note
    /// - The last case is the default case of the switch, so each case returns.
    fn variant_builder_write(&self, members: &[VariantMember<'_>]) -> Block {
        let write = |index: usize, member: &VariantMember<'_>| -> String {
            let tag: String = format!("write_tag(out, {})", member.tag);
            match &member.codec {
                Some(codec) => format!(
                    "return {}",
                    self.write_call(
                        codec,
                        &format!("std::get<{index}>(value.value).value"),
                        &tag,
                        true
                    )
                ),
                None => format!("return {tag}"),
            }
        };
        let Some((last, rest)) = members.split_last() else {
            return Block::default().with_semi("return out");
        };
        if rest.is_empty() {
            return Block::default().with_semi(write(0, last));
        }
        let mut switch: SwitchStatement = SwitchStatement::from("value.value.index()");
        for (index, member) in rest.iter().enumerate() {
            switch.add_switch_case(
                SwitchCase::from(index.to_string())
                    .with_semi(write(index, member))
                    .with_break(false),
            );
        }
        switch.add_switch_case(
            SwitchCase::default()
                .with_semi(write(rest.len(), last))
                .with_break(false),
        );
        Block::default().with_statement(switch)
    }
}

impl CppGenerator {
    //! Variant JSON

    /// Gets the body of the `write_json` function of a variant.
    ///
    /// # Note
    /// - A case is an object of its name and its value, or its name if it has no value.
    /// - A case the variant doesn't know is an object of its tag and its value in base 64.
    fn variant_write_json(&self, members: &[VariantMember<'_>]) -> Block {
        let mut switch: SwitchStatement = SwitchStatement::from("value.value.index()");
        for (index, member) in members.iter().enumerate() {
            let mut case: SwitchCase = SwitchCase::from(index.to_string()).with_break(false);
            match &member.codec {
                Some(codec) => {
                    case.add_semi(format!("begin_case(out, \"{}\")", member.name));
                    case.add_statement(Check::new(format!(
                        "{codec}::write_json(out, std::get<{index}>(value.value).value)"
                    )));
                    case.add_semi("end_case(out)");
                }
                None => case.add_semi(format!("out.string(\"{}\")", member.name)),
            }
            case.add_semi("return Error::None");
            switch.add_switch_case(case);
        }
        let unknown: Block = Block::default()
            .with_semi(format!(
                "write_unknown_case_json(out, std::get<{}>(value.value))",
                members.len()
            ))
            .with_semi("return Error::None");
        self.with_default(switch, unknown, false)
    }

    /// Gets the body of the `read_json` function of a variant.
    ///
    /// # Note
    /// - A case is by its name, or by its tag number with its encoded value in base 64.
    /// - A case without a value can be its name alone, or have a `null` value.
    fn variant_read_json(&self, members: &[VariantMember<'_>], levels: CodecLevels) -> Block {
        let arg: &str = levels.arg();
        let mut block: Block = levels
            .enter()
            .with_semi("CaseReader reader(in)")
            .with_statement(Check::new("reader.open()"));
        if !members.is_empty() {
            block.add_semi("const std::string_view key = reader.key()");
        }
        let mut names: Block = Block::default();
        for (index, member) in members.iter().enumerate() {
            if member.codec.is_none() {
                names.add_literal(format!("if (key == \"{}\") {{", member.name));
                names.add_semi(format!("    value.value.emplace<{index}>()"));
                names.add_semi("    return Error::None");
                names.add_literal("}");
            }
        }
        names.add_semi("return Error::UnknownCase");
        block.add_literal("if (reader.is_name()) {");
        block.add_statement(Indented::new(names));
        block.add_literal("}");
        block.add_semi("Error error = Error::None");
        let mut is_first: bool = true;
        for (index, member) in members.iter().enumerate() {
            let emplace: String = format!("value.value.emplace<{index}>()");
            for is_tag in [false, true] {
                let key: String = if is_tag {
                    member.tag.to_string()
                } else {
                    member.name.to_string()
                };
                let start: &str = if is_first { "if" } else { "} else if" };
                block.add_literal(format!("{start} (key == \"{key}\") {{"));
                is_first = false;
                let read: Block = match (&member.codec, is_tag) {
                    (Some(codec), false) => Block::default().with_semi(format!(
                        "error = read_json_value<{codec}>(in, {emplace}.value{arg})"
                    )),
                    (Some(codec), true) => Block::default().with_semi(format!(
                        "error = reader.read_encoded<{codec}>({emplace}.value{arg})"
                    )),
                    (None, false) => Block::default()
                        .with_semi(emplace.as_str())
                        .with_semi("error = reader.read_empty()"),
                    (None, true) => Block::default()
                        .with_semi(emplace.as_str())
                        .with_semi("error = reader.read_encoded_empty()"),
                };
                block.add_statement(Indented::new(read));
            }
        }
        let unknown: String = format!(
            "error = reader.read_unknown(value.value.emplace<{}>())",
            members.len()
        );
        if members.is_empty() {
            block.add_semi(unknown);
        } else {
            block.add_literal("} else {");
            block.add_semi(format!("    {unknown}"));
            block.add_literal("}");
        }
        block
            .with_literal("if (error != Error::None) {")
            .with_semi("    return error")
            .with_literal("}")
            .with_semi("return reader.close()")
    }
}
