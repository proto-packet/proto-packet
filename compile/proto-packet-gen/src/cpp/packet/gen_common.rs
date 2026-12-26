use crate::Docs;
use crate::cpp::{CodecLevels, CppGenerator, FunctionDef, Indented, ProjectContext};
use code_gen::{Block, EmptyLine, Literal, Statement, WithStatements};
use proto_packet_tree::{QualifiedNameRef, TypeDec, WithComments, WithDeprecated};

impl CppGenerator {
    //! Docs

    /// Gets the doc comment of the `type_dec`.
    pub(crate) fn type_docs(&self, type_dec: &TypeDec) -> Vec<String> {
        self.doc_lines(&Docs::of_type(type_dec))
    }

    /// Gets the doc comment of the `member` of a type.
    pub(crate) fn member_docs<M>(&self, member: &M) -> Vec<String>
    where
        M: WithComments + WithDeprecated,
    {
        self.doc_lines(&Docs::of_member(member))
    }

    /// Gets the lines of the doc comment of the `docs`, each after its `///`.
    fn doc_lines(&self, docs: &Docs) -> Vec<String> {
        docs.markdown_lines("@deprecated")
            .into_iter()
            .map(|line: String| {
                if line.is_empty() {
                    line
                } else {
                    format!(" {}", self.doc_text(line.as_str()))
                }
            })
            .collect()
    }

    /// Gets the text of the doc `line`, with the backslashes at its end in backticks.
    ///
    /// # Note
    /// - C++ joins a line that ends in a `\` to the next one, even if the line is a comment.
    fn doc_text(&self, line: &str) -> String {
        let text: &str = line.trim_end_matches('\\');
        let backslashes: &str = &line[text.len()..];
        if backslashes.is_empty() {
            line.to_string()
        } else {
            format!("{text}`{backslashes}`")
        }
    }
}

impl CppGenerator {
    //! Deprecated

    /// Gets the attribute before a declaration, if it `is_deprecated`. (ex: `[[deprecated]] `)
    pub(crate) const fn deprecated(&self, is_deprecated: bool) -> &'static str {
        if is_deprecated { "[[deprecated]] " } else { "" }
    }

    /// Gets the `name` of the declaration of the `element`, after the attribute if it is deprecated.
    ///
    /// # Note
    /// - The attribute of a class is after its `struct` or `class`. (ex: `struct [[deprecated]] A`)
    pub(crate) fn deprecated_name<E>(&self, name: &str, element: &E) -> String
    where
        E: WithDeprecated,
    {
        format!("{}{name}", self.deprecated(element.is_deprecated()))
    }
}

impl CppGenerator {
    //! Codec Functions

    /// Gets the levels of the codec of the type with the linked `name`.
    pub(crate) fn codec_levels(
        &self,
        cx: &ProjectContext,
        name: QualifiedNameRef<'_>,
    ) -> CodecLevels {
        CodecLevels::new(cx.levels().named_levels(name))
    }

    /// Gets the body of the declaration of the codec of the type with the linked `name`.
    ///
    /// # Note
    /// - A message or a variant has the `tags` of its fields or cases, from smallest.
    /// - A message or a variant compares two values too, by their encoded bytes.
    /// - A fixed-size type reads and checks a value at a pointer too.
    /// - A type that isn't a plain struct has a builder, which the codec encodes too.
    pub(crate) fn codec_body(
        &self,
        cx: &ProjectContext,
        name: QualifiedNameRef<'_>,
        tags: Option<&[u16]>,
        is_fixed: bool,
        has_builder: bool,
    ) -> Block {
        let cpp_type: String = self.qualified_name(cx, name);
        let levels: CodecLevels = self.codec_levels(cx, name);
        let mut block: Block = Block::default()
            .with_semi(format!("using Value = {cpp_type}"))
            .with_semi(format!("using Ref = {cpp_type}Ref"))
            .with_semi(format!("using View = {cpp_type}View"));
        if has_builder {
            block.add_semi(format!("using Builder = {cpp_type}Builder"));
        }
        block.add_empty_line();
        if let Some(traits) = levels.traits() {
            block.add_statement(traits);
            block.add_empty_line();
        }
        if let Some(tags) = tags {
            let tags: Vec<String> = tags.iter().map(u16::to_string).collect();
            block.add_semi(format!(
                "static constexpr std::array<std::uint16_t, {}> tags = {{{}}}",
                tags.len(),
                tags.join(", ")
            ));
            block.add_empty_line();
        }
        block.add_statement(self.codec_function_decs(is_fixed, levels));
        if tags.is_some() {
            block.add_semi("static std::strong_ordering compare(const Value& a, const Value& b)");
        }
        let param: &str = levels.param();
        if is_fixed {
            block.add_semi(format!(
                "static Error validate_fixed(const std::uint8_t* p{param})"
            ));
        }
        block.add_semi(format!("static Error validate(Bytes bytes{param})"));
        if has_builder {
            block.add_semi(format!(
                "static Error measure(const Builder& value, std::size_t& len{param})"
            ));
            block.add_semi("static std::uint8_t* write(const Builder& value, std::uint8_t* out)");
        }
        block
    }

    /// Gets the declarations of the functions of a codec with the `levels`, after its `Value` type.
    ///
    /// # Note
    /// - A fixed-size type reads a value at a pointer too.
    pub(crate) fn codec_function_decs(&self, is_fixed: bool, levels: CodecLevels) -> Block {
        let param: &str = levels.param();
        let mut block: Block = Block::default();
        block.add_semi(format!(
            "static Error measure(const Value& value, std::size_t& len{param})"
        ));
        block.add_semi("static std::uint8_t* write(const Value& value, std::uint8_t* out)");
        if is_fixed {
            block.add_semi(format!(
                "static Error read_fixed(const std::uint8_t* p, Value& value{param})"
            ));
        }
        block.add_semi(format!(
            "static Error read(Bytes bytes, Value& value{param})"
        ));
        block.add_semi("static Error write_json(JsonWriter& out, const Value& value)");
        block.add_semi(format!(
            "static Error read_json(JsonReader& in, Value& value{param})"
        ));
        block
    }

    /// Adds the parameter of the `levels` to the `function`, if its codec takes them.
    fn with_levels_param(&self, function: FunctionDef, levels: CodecLevels) -> FunctionDef {
        if levels.is_counted() {
            function.with_param("int", "levels")
        } else {
            function
        }
    }

    /// Gets the definition of the function with the `name` of the codec of the C++ type
    /// `cpp_type`, which checks encoded bytes. (ex: `validate_fixed`)
    pub(crate) fn validate_function(
        &self,
        cpp_type: &str,
        name: &str,
        levels: CodecLevels,
        body: Block,
    ) -> FunctionDef {
        let (param_type, param): (&str, &str) = if name == "validate" {
            ("Bytes", "bytes")
        } else {
            ("const std::uint8_t*", "p")
        };
        let function: FunctionDef =
            FunctionDef::new(format!("inline Error Type<{cpp_type}>::{name}"))
                .with_param(param_type, param);
        self.with_levels_param(function, levels).with_body(body)
    }

    /// Gets the definition of the function with the `name` of the codec of the C++ type
    /// `cpp_type`, which encodes a builder. (ex: `measure`)
    pub(crate) fn builder_function(
        &self,
        cpp_type: &str,
        name: &str,
        levels: CodecLevels,
        body: Block,
    ) -> FunctionDef {
        let function: FunctionDef = if name == "measure" {
            let function: FunctionDef =
                FunctionDef::new(format!("inline Error Type<{cpp_type}>::measure"))
                    .with_param("const Builder&", "value")
                    .with_param("std::size_t&", "len");
            self.with_levels_param(function, levels)
        } else {
            FunctionDef::new(format!("inline std::uint8_t* Type<{cpp_type}>::write"))
                .with_param("const Builder&", "value")
                .with_param("std::uint8_t*", "out")
        };
        function.with_body(body)
    }

    /// Gets the call that adds the length of the `value` of the `codec` to the `len`.
    ///
    /// # Note
    /// - A builder's value is any source of a value. (see `proto_packet::codec::measure_source`)
    /// - The `levels` are of the codec of the type that holds the value.
    pub(crate) fn measure_call(
        &self,
        codec: &str,
        value: &str,
        len: &str,
        is_source: bool,
        levels: CodecLevels,
    ) -> String {
        let function: &str = if is_source {
            "measure_source"
        } else {
            "measure_value"
        };
        format!("{function}<{codec}>({value}, {len}{})", levels.arg())
    }

    /// Gets the call that writes the `value` of the `codec` at `out`.
    pub(crate) fn write_call(
        &self,
        codec: &str,
        value: &str,
        out: &str,
        is_source: bool,
    ) -> String {
        if is_source {
            format!("write_source<{codec}>({value}, {out})")
        } else {
            format!("{codec}::write({value}, {out})")
        }
    }

    /// Gets the definition of the codec function with the `name` of the C++ type `cpp_type`.
    ///
    /// # Note
    /// - A function that measures or reads a value takes the `levels` if the codec takes them.
    pub(crate) fn codec_function(
        &self,
        cpp_type: &str,
        name: &str,
        levels: CodecLevels,
        body: Block,
    ) -> FunctionDef {
        let levels_param: &str = if levels.is_counted() { "levels" } else { "" };
        let (result, params): (&str, [(&str, &str); 3]) = match name {
            "measure" => (
                "Error",
                [
                    ("const Value&", "value"),
                    ("std::size_t&", "len"),
                    ("int", levels_param),
                ],
            ),
            "write" => (
                "std::uint8_t*",
                [
                    ("const Value&", "value"),
                    ("std::uint8_t*", "out"),
                    ("", ""),
                ],
            ),
            "read_fixed" => (
                "Error",
                [
                    ("const std::uint8_t*", "p"),
                    ("Value&", "value"),
                    ("int", levels_param),
                ],
            ),
            "read" => (
                "Error",
                [
                    ("Bytes", "bytes"),
                    ("Value&", "value"),
                    ("int", levels_param),
                ],
            ),
            "write_json" => (
                "Error",
                [("JsonWriter&", "out"), ("const Value&", "value"), ("", "")],
            ),
            _ => (
                "Error",
                [
                    ("JsonReader&", "in"),
                    ("Value&", "value"),
                    ("int", levels_param),
                ],
            ),
        };
        let mut function: FunctionDef =
            FunctionDef::new(format!("inline {result} Type<{cpp_type}>::{name}"));
        for (param_type, param) in params {
            if !param.is_empty() {
                function = function.with_param(param_type, param);
            }
        }
        function.with_body(body)
    }

    /// Gets a `switch` on the `expression` of the `cases`, each a label and the statement it runs.
    ///
    /// # Note
    /// - The cases that run the same statement one after another share it.
    /// - Any other value runs the `default` statement, which is all there is without cases.
    pub(crate) fn merged_switch(
        &self,
        expression: &str,
        cases: Vec<(String, String)>,
        default: &str,
    ) -> Block {
        if cases.is_empty() {
            return Block::default().with_semi(default);
        }
        let mut inner: Block = Block::default();
        let mut start: usize = 0;
        while start < cases.len() {
            let statement: &str = cases[start].1.as_str();
            let mut end: usize = start;
            while end + 1 < cases.len() && cases[end + 1].1 == statement {
                end += 1;
            }
            for (label, _) in &cases[start..end] {
                inner.add_literal(format!("case {label}:"));
            }
            inner.add_literal(format!("case {}: {{", cases[end].0));
            inner.add_statement(Indented::new(Block::default().with_semi(statement)));
            inner.add_literal("}");
            start = end + 1;
        }
        inner.add_literal("default: {");
        inner.add_statement(Indented::new(Block::default().with_semi(default)));
        inner.add_literal("}");
        Block::default()
            .with_literal(format!("switch ({expression}) {{"))
            .with_statement(Indented::new(inner))
            .with_literal("}")
    }

    /// Gets the block of the `statements`, with an empty line between each two.
    pub(crate) fn spaced(&self, statements: Vec<Box<dyn Statement>>) -> Block {
        let mut block: Block = Block::default();
        for (index, statement) in statements.into_iter().enumerate() {
            if index > 0 {
                block.add_statement(EmptyLine::default());
            }
            block.add_boxed_statement(statement);
        }
        block
    }
}

impl CppGenerator {
    //! Operators

    /// Gets the declarations of the operators of the type with the C++ `name`, and their docs.
    ///
    /// # Note
    /// - A message and a variant are ordered by their encoded bytes.
    pub(crate) fn operator_decs(&self, name: &str, is_by_bytes: bool) -> Vec<Box<dyn Statement>> {
        let order: &str = if is_by_bytes {
            "by their encoded bytes"
        } else {
            "field by field"
        };
        let equal: Block = Block::default()
            .with_literal(Literal::from(
                "/// Checks if `a` and `b` are equal, as the format sees them.",
            ))
            .with_semi(format!(
                "inline bool operator==(const {name}& a, const {name}& b)"
            ));
        let compare: Block = Block::default()
            .with_literal(Literal::from(format!("/// Compares `a` and `b`, {order}.")))
            .with_semi(format!(
                "inline std::strong_ordering operator<=>(const {name}& a, const {name}& b)"
            ));
        vec![Box::new(equal), Box::new(compare)]
    }

    /// Gets the definition of the `==` operator of the type with the C++ `name`.
    pub(crate) fn equal_operator(&self, name: &str, body: Block) -> FunctionDef {
        FunctionDef::new("inline bool operator==")
            .with_param(format!("const {name}&"), "a")
            .with_param(format!("const {name}&"), "b")
            .with_body(body)
    }

    /// Gets the definition of the `<=>` operator of the type with the C++ `name`.
    pub(crate) fn compare_operator(&self, name: &str, body: Block) -> FunctionDef {
        FunctionDef::new("inline std::strong_ordering operator<=>")
            .with_param(format!("const {name}&"), "a")
            .with_param(format!("const {name}&"), "b")
            .with_body(body)
    }

    /// Gets the body of the `<=>` operator of a message or a variant with the `cpp_type`.
    pub(crate) fn compare_by_bytes(&self, cpp_type: &str) -> Block {
        Block::default().with_semi(format!(
            "return proto_packet::codec::Type<{cpp_type}>::compare(a, b)"
        ))
    }

    /// Gets the definition of the `compare` function of the codec of the C++ type `cpp_type`.
    ///
    /// # Note
    /// - A message or a variant is compared by its encoded bytes, without writing it.
    pub(crate) fn compare_function(&self, cpp_type: &str, body: Block) -> FunctionDef {
        FunctionDef::new(format!(
            "inline std::strong_ordering Type<{cpp_type}>::compare"
        ))
        .with_param("const Value&", "a")
        .with_param("const Value&", "b")
        .with_body(body)
    }
}
