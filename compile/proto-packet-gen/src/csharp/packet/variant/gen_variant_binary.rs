use crate::csharp::packet::variant::VariantCaseContext;
use crate::csharp::{CSharpContext, CSharpGenerator};
use code_gen::WithStatements;
use code_gen::csharp::{Function, SwitchCase, SwitchStatement};

impl CSharpGenerator {
    //! Constants

    /// The statement that rejects a `null` value.
    pub(crate) const THROW_NULL: &str =
        "throw new global::System.ArgumentNullException(nameof(value))";

    /// The variants of the runtime.
    pub(crate) const VARIANTS: &str = "global::ProtoPacket.Codecs.Variants";
}

impl CSharpGenerator {
    //! Variant Binary

    /// Generates the `Write` function of the codec of a variant with the `cases`.
    pub(super) fn gen_variant_write(
        &self,
        context: &CSharpContext,
        cases: &[VariantCaseContext],
        type_path: &str,
    ) -> Function {
        let mut switch: SwitchStatement = SwitchStatement::from("value");
        for case in cases {
            let tag: String = format!("writer.WriteU16({})", case.tag_number());
            let class: String = format!("{type_path}.{}", case.ident());
            let switch_case: SwitchCase = match case.value_tag() {
                Some(value_tag) => SwitchCase::from(format!("{class} item"))
                    .with_semi(tag)
                    .with_semi(format!(
                        "{}.Write(ref writer, item.Value, levels)",
                        context.codec_of(value_tag)
                    )),
                None => SwitchCase::from(class).with_semi(tag),
            };
            switch.add_switch_case(switch_case);
        }
        switch.add_switch_case(
            SwitchCase::from(format!("{type_path}.Unrecognized item")).with_semi(format!(
                "{}.WriteUnrecognized(ref writer, item.TagNumber, item.Value)",
                Self::VARIANTS
            )),
        );
        switch.add_switch_case(self.default_throw());
        self.codec_write(type_path)
            .with_semi(Self::BELOW)
            .with_statement(switch)
    }

    /// Generates the `Read` function of the codec of a variant with the `cases`.
    ///
    /// # Note
    /// - A case without a value has no bytes after its tag number.
    /// - A case the type doesn't know is kept with its encoded value.
    pub(super) fn gen_variant_read(
        &self,
        context: &CSharpContext,
        cases: &[VariantCaseContext],
        type_path: &str,
    ) -> Function {
        let mut switch: SwitchStatement = SwitchStatement::from("tag");
        for case in cases {
            let class: String = format!("{type_path}.{}", case.ident());
            let mut switch_case: SwitchCase =
                SwitchCase::from(case.tag_number().to_string()).with_break(false);
            match case.value_tag() {
                Some(value_tag) => switch_case.add_semi(format!(
                    "return new {class}({}.Read(field, levels))",
                    context.codec_of(value_tag)
                )),
                None => {
                    switch_case.add_semi("global::ProtoPacket.Codecs.Check.Exact(field, 0)");
                    switch_case.add_semi(format!("return new {class}()"));
                }
            }
            switch.add_switch_case(switch_case);
        }
        switch.add_switch_case(SwitchCase::default().with_break(false).with_semi(format!(
            "return new {type_path}.Unrecognized(tag, field.ToArray())"
        )));
        self.codec_read(type_path)
            .with_semi(Self::BELOW)
            .with_semi(format!("ushort tag = {}.Tag(source)", Self::VARIANTS))
            .with_semi(format!(
                "{} field = source[{}.TagSize..]",
                Self::BYTES,
                Self::VARIANTS
            ))
            .with_statement(switch)
    }

    /// Generates the `Validate` function of the codec of a variant with the `cases`.
    ///
    /// # Note
    /// - The bytes are checked like they are read, without reading the value.
    /// - A case the type doesn't know is valid.
    pub(super) fn gen_variant_validate(
        &self,
        context: &CSharpContext,
        cases: &[VariantCaseContext],
    ) -> Function {
        let function: Function = self.codec_validate().with_semi(Self::BELOW);
        if cases.is_empty() {
            return function.with_semi(format!("_ = {}.Tag(source)", Self::VARIANTS));
        }
        let mut switch: SwitchStatement = SwitchStatement::from("tag");
        for case in cases {
            let validate: String = match case.value_tag() {
                Some(value_tag) => format!(
                    "{}.Validate(field, levels)",
                    context.ref_codec_of(value_tag)
                ),
                None => "global::ProtoPacket.Codecs.Check.Exact(field, 0)".to_string(),
            };
            switch.add_switch_case(
                SwitchCase::from(case.tag_number().to_string()).with_semi(validate),
            );
        }
        function
            .with_semi(format!("ushort tag = {}.Tag(source)", Self::VARIANTS))
            .with_semi(format!(
                "{} field = source[{}.TagSize..]",
                Self::BYTES,
                Self::VARIANTS
            ))
            .with_statement(switch)
    }

    /// Generates the `AreEqual` function of the codec of a variant with the `cases`.
    pub(super) fn gen_variant_are_equal(
        &self,
        context: &CSharpContext,
        cases: &[VariantCaseContext],
        type_path: &str,
    ) -> Function {
        let mut switch: SwitchStatement = SwitchStatement::from("x");
        for (index, case) in cases.iter().enumerate() {
            let class: String = format!("{type_path}.{}", case.ident());
            let switch_case: SwitchCase = match case.value_tag() {
                Some(value_tag) => {
                    let codec: String = context.codec_of(value_tag);
                    let other: String = format!("other{index}");
                    let is_equal: String = format!("{codec}.AreEqual(item.Value, {other}.Value)");
                    SwitchCase::from(format!("{class} item"))
                        .with_semi(format!("return y is {class} {other} && {is_equal}"))
                }
                None => SwitchCase::from(class.clone()).with_semi(format!("return y is {class}")),
            };
            switch.add_switch_case(switch_case.with_break(false));
        }
        let index: usize = cases.len();
        switch.add_switch_case(
            SwitchCase::from(format!("{type_path}.Unrecognized item"))
                .with_break(false)
                .with_semi(format!(
                    "return y is {type_path}.Unrecognized other{index} && {}.AreEqual(\
                     item.TagNumber, item.Value, other{index}.TagNumber, other{index}.Value)",
                    Self::VARIANTS
                )),
        );
        switch.add_switch_case(
            SwitchCase::default()
                .with_break(false)
                .with_semi("return y is null"),
        );
        self.codec_are_equal(type_path).with_statement(switch)
    }

    /// Generates the `Hash` function of the codec of a variant with the `cases`.
    pub(super) fn gen_variant_hash(
        &self,
        context: &CSharpContext,
        cases: &[VariantCaseContext],
        type_path: &str,
    ) -> Function {
        let mut switch: SwitchStatement = SwitchStatement::from("value");
        for case in cases {
            let class: String = format!("{type_path}.{}", case.ident());
            let tag: u16 = case.tag_number();
            let switch_case: SwitchCase = match case.value_tag() {
                Some(value_tag) => SwitchCase::from(format!("{class} item")).with_semi(format!(
                    "return global::System.HashCode.Combine({tag}, {}.Hash(item.Value))",
                    context.codec_of(value_tag)
                )),
                None => SwitchCase::from(class).with_semi(format!("return {tag}")),
            };
            switch.add_switch_case(switch_case.with_break(false));
        }
        switch.add_switch_case(
            SwitchCase::from(format!("{type_path}.Unrecognized item"))
                .with_break(false)
                .with_semi(format!(
                    "return {}.Hash(item.TagNumber, item.Value)",
                    Self::VARIANTS
                )),
        );
        switch.add_switch_case(
            SwitchCase::default()
                .with_break(false)
                .with_semi("return 0"),
        );
        self.codec_hash(type_path).with_statement(switch)
    }

    /// Creates the default case of a switch on a value, which is `null`.
    pub(crate) fn default_throw(&self) -> SwitchCase {
        SwitchCase::default()
            .with_break(false)
            .with_semi(Self::THROW_NULL)
    }
}
