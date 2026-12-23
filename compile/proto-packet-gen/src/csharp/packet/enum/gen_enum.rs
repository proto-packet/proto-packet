use crate::Docs;
use crate::csharp::{CSharpContext, CSharpGenerator};
use code_gen::csharp::{
    Access, Enum as EnumDec, EnumCase as EnumCaseDec, Function, IfStatement, Struct, SwitchCase,
    SwitchStatement, WithAccess, WithFunctions, WithProperties,
};
use code_gen::{Block, Statement, WithStatements};
use proto_packet_tree::{Enum, EnumCase, QualifiedNameRef, TypeDec, WithCaseName, WithDeprecated};

impl CSharpGenerator {
    //! Constants

    /// The enums of the runtime.
    const ENUMS: &str = "global::ProtoPacket.Codecs.Enums";
}

impl CSharpGenerator {
    //! Enum

    /// Generates the enum and the codec of the `enumeration` with the linked `name`.
    ///
    /// # Note
    /// - A C# enum holds any tag number, so a case the type doesn't know is kept.
    pub(crate) fn gen_enum(
        &self,
        context: &CSharpContext,
        name: QualifiedNameRef<'_>,
        type_dec: &TypeDec,
        enumeration: &Enum,
    ) -> Vec<String> {
        let type_ident: &str = self.type_ident(enumeration);
        let type_path: String = context.type_path(name);
        let mut dec: EnumDec = EnumDec::from(type_ident)
            .with_access(Access::Public)
            .with_underlying_type("ushort");
        self.add_docs(&mut dec, &Docs::of_type(type_dec), None);
        self.add_obsolete(&mut dec, type_dec.is_deprecated());
        let cases: Vec<(&str, String)> = self.enum_cases(enumeration, type_path.as_str());
        for case in enumeration.cases() {
            let name: &str = case.case_name().value();
            let ident: &str = self.enum_case_ident(case);
            let mut case_dec: EnumCaseDec =
                EnumCaseDec::from(self.obsolete_line(ident, case.is_deprecated()))
                    .with_value(case.tag_number().to_string());
            let fallback: String = format!("The <c>{name}</c> case.");
            self.add_docs(
                &mut case_dec,
                &Docs::of_member(case),
                Some(fallback.as_str()),
            );
            dec.add_case(case_dec);
        }
        let codec: Struct = self.gen_enum_codec(&cases, type_path.as_str(), type_ident);
        let codec: Struct = self.with_obsolete(codec, type_dec.is_deprecated());
        vec![dec.to_code(), codec.to_code()]
    }

    /// Gets the name and the C# value of each case of the `enumeration` of the C# `type_path`.
    fn enum_cases<'a>(&self, enumeration: &'a Enum, type_path: &str) -> Vec<(&'a str, String)> {
        enumeration
            .cases()
            .iter()
            .map(|case: &EnumCase| {
                let name: &str = case.case_name().value();
                (name, format!("{type_path}.{}", self.enum_case_ident(case)))
            })
            .collect()
    }

    /// Generates the codec of an enum with the `cases` and the C# `type_path`.
    ///
    /// # Note
    /// - The `cases` have their names and their C# values.
    fn gen_enum_codec(
        &self,
        cases: &[(&str, String)],
        type_path: &str,
        type_ident: &str,
    ) -> Struct {
        let enums: &str = Self::ENUMS;
        let tag: String = format!("{enums}.Tag((ushort)value)");
        let size: String = format!("{enums}.Size");
        self.codec_struct(type_path, type_ident)
            .with_property(self.codec_property(
                "Size",
                "int",
                &size,
                "Gets the size of every encoded value.",
            ))
            .with_property(self.codec_property(
                "IsNeverZero",
                "bool",
                "true",
                "Checks if no value is zeros or no bytes.",
            ))
            .with_property(self.codec_property(
                "IsTextKey",
                "bool",
                "true",
                "Checks if a value is a key of a JSON object.",
            ))
            .with_function(
                self.codec_write(type_path)
                    .with_semi(format!("writer.WriteU16({tag})")),
            )
            .with_function(
                self.codec_read(type_path)
                    .with_semi(format!("return ({type_path}){enums}.Read(source)")),
            )
            .with_function(
                self.codec_compare(type_path)
                    .with_semi("return ((ushort)x).CompareTo((ushort)y)"),
            )
            .with_function(self.codec_are_equal(type_path).with_semi("return x == y"))
            .with_function(self.codec_hash(type_path).with_semi("return (int)value"))
            .with_function(self.gen_enum_write_json(cases, type_path, "PlainString", "Number"))
            .with_function(self.gen_enum_read_json(type_path))
            .with_function(self.gen_enum_write_json(cases, type_path, "Name", "NameNumber"))
            .with_function(self.gen_enum_read_key(cases, type_path))
    }

    /// Generates the `WriteJson` or the `WriteKey` function of the codec of an enum.
    ///
    /// # Note
    /// - A case is written as its name with the `text` function of the writer.
    /// - A case the type doesn't know is written as its tag number with the `number` function.
    fn gen_enum_write_json(
        &self,
        cases: &[(&str, String)],
        type_path: &str,
        text: &str,
        number: &str,
    ) -> Function {
        let mut switch: SwitchStatement = SwitchStatement::from("value");
        for (name, value) in cases {
            let write: String = format!("writer.{text}(\"{name}\"u8)");
            switch.add_switch_case(SwitchCase::from(value.as_str()).with_semi(write));
        }
        let unknown: String = format!("writer.{number}({}.Tag((ushort)value))", Self::ENUMS);
        switch.add_switch_case(SwitchCase::default().with_semi(unknown));
        let function: Function = if text == "Name" {
            self.codec_write_key(type_path)
        } else {
            self.codec_write_json(type_path)
        };
        function.with_statement(switch)
    }

    /// Generates the `ReadJson` function of the codec of an enum.
    ///
    /// # Note
    /// - A case is read from its name, from its tag number or from the text of its tag number.
    fn gen_enum_read_json(&self, type_path: &str) -> Function {
        let key: Block = Block::default().with_semi(format!(
            "return ReadKey({}.Utf8(ref reader))",
            Self::JSON_READ
        ));
        self.codec_read_json(type_path)
            .with_statement(
                IfStatement::from(
                    "reader.TokenType == global::System.Text.Json.JsonTokenType.String",
                )
                .with_success_statements(key),
            )
            .with_semi(format!(
                "return ({type_path}){}.ReadJson(ref reader)",
                Self::ENUMS
            ))
    }

    /// Generates the `ReadKey` function of the codec of an enum with the `cases`.
    fn gen_enum_read_key(&self, cases: &[(&str, String)], type_path: &str) -> Function {
        let mut function: Function = self.codec_read_key(type_path);
        for (name, value) in cases {
            let condition: String =
                format!("global::System.MemoryExtensions.SequenceEqual(key, \"{name}\"u8)");
            let found: Block = Block::default().with_semi(format!("return {value}"));
            function.add_statement(IfStatement::from(condition).with_success_statements(found));
        }
        function.with_semi(format!("return ({type_path}){}.ReadKey(key)", Self::ENUMS))
    }
}
