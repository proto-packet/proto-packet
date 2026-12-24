use crate::cpp::{CppGenerator, FunctionDef};
use code_gen::{Block, WithStatements};

impl CppGenerator {
    //! Constants

    /// The parameters of the function that visits the fields of a value.
    ///
    /// # Note
    /// - The type `V` is a native struct or message, which can be constant.
    const FIELDS_TEMPLATE: &str = "template <typename V, typename F>";
}

impl CppGenerator {
    //! Fields

    /// Gets the declaration of the function of a codec that visits the fields of a value.
    pub(crate) fn for_each_field_dec(&self) -> Block {
        Block::default()
            .with_literal(Self::FIELDS_TEMPLATE)
            .with_semi("static void for_each_field(V& value, F& f)")
    }

    /// Gets the definition of the function that visits the `fields` of a `cpp_type`.
    ///
    /// # Note
    /// - Each of the `fields` is its C++ identifier, its name in the schema and its tag number.
    /// - A field of a struct has a tag number of 0.
    pub(crate) fn for_each_field_function<'a, I>(&self, cpp_type: &str, fields: I) -> Block
    where
        I: Iterator<Item = (&'a str, &'a str, u16)>,
    {
        let mut body: Block = Block::default();
        for (ident, name, tag) in fields {
            body.add_semi(format!(
                "f(FieldInfo{{.name = \"{name}\", .tag = {tag}}}, value.{ident})"
            ));
        }
        Block::default()
            .with_literal(Self::FIELDS_TEMPLATE)
            .with_statement(
                FunctionDef::new(format!("void Type<{cpp_type}>::for_each_field"))
                    .with_param("V&", "value")
                    .with_param("F&", "f")
                    .with_body(body),
            )
    }
}
