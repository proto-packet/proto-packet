use crate::jvm::{JvmFile, JvmGenerator, JvmNames};
use crate::kotlin::{KotlinGenerator, Locals};
use crate::{Docs, GenError};
use code_gen::WithStatements;
use code_gen::kotlin::{
    Access, Class, EnumClass, EnumConstant, Interface, Modifier, Object, Property, Signature, Var,
    WithAccess, WithAnnotations, WithComments, WithCompanion, WithExpression, WithFunctions,
    WithModifiers, WithNestedTypes, WithProperties, WithResult, WithSupertypes, WithVarParams,
};
use proto_packet_tree::{
    Enum as SchemaEnum, EnumCase, ModPath, TypeDec, WithCaseName, WithDeprecated,
};

impl KotlinGenerator {
    //! Enum

    /// Generates the sealed interface of the `enumeration`.
    ///
    /// # Note
    /// - Its known cases are the constants of its nested `Known` enum, which have aliases.
    /// - Its nested `Unrecognized` class keeps a tag number it doesn't know.
    /// - It has no function bodies, which would initialize it before its `Known` enum.
    pub(crate) fn gen_enum(
        &self,
        file: &JvmFile<'_>,
        mod_path: &ModPath,
        type_dec: &TypeDec,
        enumeration: &SchemaEnum,
    ) -> Result<Interface, GenError> {
        let locals: Locals = Locals::new(file);
        let names: Vec<String> = self.enum_case_names(mod_path, type_dec, enumeration.cases())?;
        let name: &str = file.type_name();
        let mut interface: Interface = Interface::from(name)
            .with_modifier(Modifier::Sealed)
            .with_supertype(file.rt("PacketEnum"));
        interface.add_nested_type(self.gen_known_enum(file, &locals, enumeration, &names));
        interface.add_nested_type(self.gen_unrecognized_enum_case(file, &locals));

        let mut companion: Object = Object::default();
        for (case, constant) in enumeration.cases().iter().zip(&names) {
            let mut alias: Property = Property::from(Var::from((constant.as_str(), name)))
                .with_annotation(file.name("kotlin.jvm.JvmField"))
                .with_initializer(format!("{}.{constant}", Self::KNOWN));
            self.add_case_docs(file, &mut alias, case);
            companion.add_property(alias);
        }
        let enum_codec: String = file.rt("codec.EnumCodec");
        companion.add_property(self.gen_codec_property(
            file,
            enum_codec.as_str(),
            format!(
                "{enum_codec}({}.entries.toTypedArray<{name}>(), ::{})",
                Self::KNOWN,
                Self::UNRECOGNIZED
            ),
        ));
        let codec: &str = Self::CODEC_FIELD;
        let tag_number: &str = locals.tag_number.as_str();
        companion.add_function(
            self.gen_static(
                file,
                Signature::from("fromTagNumber")
                    .with_result(name)
                    .with_param(Var::from((tag_number, file.kt("Int")))),
            )
            .with_comment(format!(
                " Gets the case with the `{tag_number}`, which is known or unrecognized."
            ))
            .with_comment("")
            .with_comment(
                " @throws IllegalArgumentException if the tag number is not from 1 to 65535",
            )
            .with_expression(format!("{codec}.of({tag_number})")),
        );
        companion.add_function(self.gen_decode_all(file, &locals));
        companion.add_function(
            self.gen_decode_signature(file, &locals)
                .with_expression(format!(
                    "{codec}.decode({}, {}, {}, {})",
                    locals.bytes, locals.start, locals.end, locals.levels
                )),
        );
        companion.add_function(self.gen_from_json(file, &locals));
        companion.add_function(
            self.gen_read_json_signature(file, &locals)
                .with_expression(format!("{codec}.readJson({})", locals.reader)),
        );
        interface.set_companion(companion);
        let has_deprecated: bool = enumeration.cases().iter().any(EnumCase::is_deprecated);
        self.add_type_docs(file, &mut interface, type_dec, has_deprecated);
        Ok(interface)
    }

    /// Adds the docs of the `case` to the `item`, and its annotation if it is deprecated.
    fn add_case_docs<I>(&self, file: &JvmFile<'_>, item: &mut I, case: &EnumCase)
    where
        I: WithComments + WithAnnotations,
    {
        let fallback: String = format!("The `{}` case.", case.case_name());
        self.add_member_docs(file, item, &Docs::of_member(case), fallback.as_str());
    }

    /// Generates the enum of the known cases.
    fn gen_known_enum(
        &self,
        file: &JvmFile<'_>,
        locals: &Locals,
        enumeration: &SchemaEnum,
        names: &[String],
    ) -> EnumClass {
        let writer: &str = locals.writer.as_str();
        let tag_number: &str = locals.tag_number.as_str();
        let case_name: String = file.local("caseName");
        let mut known: EnumClass = EnumClass::from(Self::KNOWN)
            .with_comment(" The known cases.")
            .with_param(
                Property::from(Var::from((tag_number, file.kt("Int"))))
                    .with_access(Access::Private),
            )
            .with_param(
                Property::from(Var::from((case_name.as_str(), file.kt("String"))))
                    .with_access(Access::Private),
            )
            .with_supertype(file.type_name());
        for (case, constant) in enumeration.cases().iter().zip(names) {
            let mut enum_constant: EnumConstant = EnumConstant::from(constant.as_str())
                .with_argument(case.tag_number().get().to_string())
                .with_argument(self.string_literal(case.case_name().value()));
            self.add_case_docs(file, &mut enum_constant, case);
            known.add_constant(enum_constant);
        }
        known.add_function(
            self.gen_override("tagNumber", vec![], file.kt("Int"))
                .with_expression(format!("this.{tag_number}")),
        );
        known.add_function(
            self.gen_override("caseName", vec![], file.kt("String"))
                .with_expression(format!("this.{case_name}")),
        );
        known.add_function(
            self.gen_override("isKnown", vec![], file.kt("Boolean"))
                .with_expression("true"),
        );
        known.add_function(
            self.gen_write_json_signature(file, locals)
                .with_literal(format!("{writer}.value(this.{case_name})")),
        );
        known
    }

    /// Generates the class of a tag number the enum doesn't know.
    fn gen_unrecognized_enum_case(&self, file: &JvmFile<'_>, locals: &Locals) -> Class {
        let writer: &str = locals.writer.as_str();
        let other: &str = locals.other.as_str();
        let tag_number: &str = locals.tag_number.as_str();
        let int: String = file.kt("Int");
        let unrecognized: &str = Self::UNRECOGNIZED;
        Class::from(unrecognized)
            .with_comment(
                " A case the enum doesn't know, which keeps its tag number to write back.",
            )
            .with_comment("")
            .with_comment(
                " @throws IllegalArgumentException if the tag number is not from 1 to 65535, or \
                 is known",
            )
            .with_param(
                Property::from(Var::from((tag_number, int.as_str()))).with_access(Access::Private),
            )
            .with_supertype(file.type_name())
            .with_init_block(code_gen::Block::default().with_literal(format!(
                "{}.checkUnrecognized({tag_number})",
                Self::CODEC_FIELD
            )))
            .with_function(
                self.gen_override("tagNumber", vec![], int.clone())
                    .with_expression(format!("this.{tag_number}")),
            )
            .with_function(
                self.gen_override("caseName", vec![], file.kt("String"))
                    .with_expression(format!("this.{tag_number}.toString()")),
            )
            .with_function(
                self.gen_override("isKnown", vec![], file.kt("Boolean"))
                    .with_expression("false"),
            )
            .with_function(
                self.gen_write_json_signature(file, locals)
                    .with_literal(format!("{writer}.value(this.{tag_number}.toLong())")),
            )
            .with_function(self.gen_equals(
                file,
                locals,
                unrecognized,
                vec![format!("this.{tag_number} == {other}.{tag_number}")],
            ))
            .with_function(
                self.gen_override("hashCode", vec![], int)
                    .with_expression(format!("this.{tag_number}")),
            )
            .with_function(
                self.gen_override("toString", vec![], file.kt("String"))
                    .with_expression(format!(
                        "\"{unrecognized}({tag_number}=\" + this.{tag_number} + \")\""
                    )),
            )
    }
}
