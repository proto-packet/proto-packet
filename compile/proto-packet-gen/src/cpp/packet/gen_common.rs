use crate::Docs;
use crate::cpp::{CppGenerator, FunctionDef};
use code_gen::{Block, EmptyLine, Literal, Statement, WithStatements};
use proto_packet_tree::{TypeDec, WithComments, WithDeprecated};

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
                    format!(" {line}")
                }
            })
            .collect()
    }
}

impl CppGenerator {
    //! Codec Functions

    /// Gets the declarations of the functions of a codec, after its `Value` type.
    ///
    /// # Note
    /// - A fixed-size type reads a value at a pointer too.
    pub(crate) fn codec_function_decs(&self, is_fixed: bool) -> Block {
        let mut block: Block = Block::default();
        block.add_semi("static Error measure(const Value& value, std::size_t& len, int levels)");
        block.add_semi("static std::uint8_t* write(const Value& value, std::uint8_t* out)");
        if is_fixed {
            block.add_semi(
                "static Error read_fixed(const std::uint8_t* p, Value& value, int levels)",
            );
        }
        block.add_semi("static Error read(Bytes bytes, Value& value, int levels)");
        block.add_semi("static Error write_json(JsonWriter& out, const Value& value)");
        block.add_semi("static Error read_json(JsonReader& in, Value& value, int levels)");
        block
    }

    /// Gets the definition of the codec function with the `name` of the C++ type `cpp_type`.
    pub(crate) fn codec_function(&self, cpp_type: &str, name: &str, body: Block) -> FunctionDef {
        let (result, params): (&str, [(&str, &str); 3]) = match name {
            "measure" => (
                "Error",
                [
                    ("const Value&", "value"),
                    ("std::size_t&", "len"),
                    ("int", "levels"),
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
                    ("int", "levels"),
                ],
            ),
            "read" => (
                "Error",
                [("Bytes", "bytes"), ("Value&", "value"), ("int", "levels")],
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
                    ("int", "levels"),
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

    /// Gets the declarations of the operators of the type with the C++ `name`, & their docs.
    ///
    /// # Note
    /// - A message & a variant are ordered by their encoded bytes.
    pub(crate) fn operator_decs(&self, name: &str, is_by_bytes: bool) -> Vec<Box<dyn Statement>> {
        let order: &str = if is_by_bytes {
            "by their encoded bytes"
        } else {
            "field by field"
        };
        let equal: Block = Block::default()
            .with_literal(Literal::from(
                "/// Checks if `a` & `b` are equal, as the format sees them.",
            ))
            .with_semi(format!(
                "inline bool operator==(const {name}& a, const {name}& b)"
            ));
        let compare: Block = Block::default()
            .with_literal(Literal::from(format!("/// Compares `a` & `b`, {order}.")))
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
        let codec: String = format!("proto_packet::codec::Type<{cpp_type}>");
        Block::default().with_semi(format!(
            "return proto_packet::codec::compare_encoded<{codec}>(a, b)"
        ))
    }
}
