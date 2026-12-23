use crate::java::{JavaGenerator, Locals};
use crate::jvm::{JvmFile, JvmGenerator, JvmNames};
use crate::{Docs, GenError};
use code_gen::WithStatements;
use code_gen::java::{
    Access, Constructor, Enum, EnumConstant, Field, Function, Interface, Modifier, Record,
    Signature, Var, WithAccess, WithAnnotations, WithComments, WithConstructors, WithFields,
    WithFunctions, WithImplements, WithModifiers, WithNestedTypes, WithResult, WithVarParams,
};
use proto_packet_tree::{Enum as SchemaEnum, EnumCase, ModPath, TypeDec, WithCaseName};

impl JavaGenerator {
    //! Enum

    /// Generates the interface of the `enumeration`.
    ///
    /// # Note
    /// - Its known cases are the constants of its nested `Known` enum, which have aliases.
    /// - Its nested `Unrecognized` record keeps a tag number it doesn't know.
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
            .with_access(Access::Public)
            .with_modifier(Modifier::Sealed)
            .with_extends(file.rt("PacketEnum"));
        for (case, constant) in enumeration.cases().iter().zip(&names) {
            let mut alias: Field = Field::from((constant.as_str(), name))
                .with_initializer(format!("{}.{constant}", Self::KNOWN));
            self.add_case_docs(&mut alias, case);
            interface.add_field(alias);
        }
        let enum_codec: String = file.rt("codec.EnumCodec");
        interface.add_field(self.gen_interface_codec_field(
            file,
            enum_codec.as_str(),
            format!(
                "new {enum_codec}<>({}.values(), {}::new)",
                Self::KNOWN,
                Self::UNRECOGNIZED
            ),
        ));
        let tag_number: String = file.local("tagNumber");
        let mut from_tag_number: Function = Function::from(
            Signature::from("fromTagNumber")
                .with_result(name)
                .with_param(Var::from((tag_number.as_str(), "int"))),
        )
        .with_modifier(Modifier::Static);
        from_tag_number.add_comment(" Gets the case with a tag number.");
        from_tag_number.add_comment("");
        from_tag_number.add_comment(format!(" @param {tag_number} the tag number"));
        from_tag_number.add_comment(" @return the known case, or an unrecognized case");
        from_tag_number.add_comment(
            " @throws IllegalArgumentException if the tag number is not from 1 to 65535",
        );
        interface.add_function(
            from_tag_number.with_semi(format!("return {}.of({tag_number})", Self::CODEC_FIELD)),
        );
        interface.add_function(
            self.gen_decode_all(file, &locals)
                .with_access(Access::Package),
        );
        let codec: &str = Self::CODEC_FIELD;
        interface.add_function(
            self.gen_decode_signature(file, &locals)
                .with_access(Access::Package)
                .with_semi(format!(
                    "return {codec}.decode({}, {}, {}, {})",
                    locals.bytes, locals.start, locals.end, locals.levels
                )),
        );
        interface.add_function(
            self.gen_from_json(file, &locals)
                .with_access(Access::Package),
        );
        interface.add_function(
            self.gen_read_json_signature(file, &locals)
                .with_access(Access::Package)
                .with_semi(format!("return {codec}.readJson({})", locals.reader)),
        );
        interface.add_nested_type(self.gen_known_enum(file, &locals, enumeration, &names));
        interface.add_nested_type(self.gen_unrecognized_enum_case(file, &locals));
        self.add_type_docs(file, &mut interface, type_dec, &[]);
        Ok(interface)
    }

    /// Adds the docs of the `case` to the `item`, and its annotation if it is deprecated.
    fn add_case_docs<I>(&self, item: &mut I, case: &EnumCase)
    where
        I: WithComments + WithAnnotations,
    {
        let docs: Docs = Docs::of_member(case);
        self.add_comments_or(
            item,
            docs.comments(),
            format!("The <code>{}</code> case.", case.case_name()).as_str(),
        );
        if docs.is_deprecated() {
            self.add_deprecated(item);
        }
    }

    /// Generates the enum of the known cases.
    fn gen_known_enum(
        &self,
        file: &JvmFile<'_>,
        locals: &Locals,
        enumeration: &SchemaEnum,
        names: &[String],
    ) -> Enum {
        let writer: &str = locals.writer.as_str();
        let tag_number: String = file.local("tagNumber");
        let case_name: String = file.local("caseName");
        let mut known: Enum = Enum::from(Self::KNOWN)
            .with_implements(file.type_name())
            .with_comment(" The known cases.");
        for (case, constant) in enumeration.cases().iter().zip(names) {
            let mut enum_constant: EnumConstant = EnumConstant::from(constant.as_str())
                .with_argument(case.tag_number().get().to_string())
                .with_argument(self.string_literal(case.case_name().value()));
            self.add_case_docs(&mut enum_constant, case);
            known.add_constant(enum_constant);
        }
        known.add_field(
            Field::from((tag_number.as_str(), "int"))
                .with_access(Access::Private)
                .with_modifier(Modifier::Final),
        );
        known.add_field(
            Field::from((case_name.as_str(), "String"))
                .with_access(Access::Private)
                .with_modifier(Modifier::Final),
        );
        known.add_constructor(
            Constructor::from(Self::KNOWN)
                .with_param(Var::from((tag_number.as_str(), "int")))
                .with_param(Var::from((case_name.as_str(), "String")))
                .with_semi(format!("this.{tag_number} = {tag_number}"))
                .with_semi(format!("this.{case_name} = {case_name}")),
        );
        known.add_function(
            self.gen_public_function("tagNumber", "int")
                .with_annotation("Override")
                .with_semi(format!("return this.{tag_number}")),
        );
        known.add_function(
            self.gen_public_function("caseName", "String")
                .with_annotation("Override")
                .with_semi(format!("return this.{case_name}")),
        );
        known.add_function(
            self.gen_public_function("isKnown", "boolean")
                .with_annotation("Override")
                .with_semi("return true"),
        );
        known.add_function(
            self.gen_write_json_signature(file, locals)
                .with_semi(format!("{writer}.value(this.{case_name})")),
        );
        known
    }

    /// Generates the record of a tag number the enum doesn't know.
    fn gen_unrecognized_enum_case(&self, file: &JvmFile<'_>, locals: &Locals) -> Record {
        let writer: &str = locals.writer.as_str();
        let tag_number: String = file.local("tagNumber");
        Record::from(Self::UNRECOGNIZED)
            .with_implements(file.type_name())
            .with_comment(
                " A case the enum doesn't know, which keeps its tag number to write back.",
            )
            .with_comment("")
            .with_comment(format!(" @param {tag_number} the tag number"))
            .with_param(Var::from((tag_number.as_str(), "int")))
            .with_constructor(
                Constructor::from(Self::UNRECOGNIZED)
                    .with_access(Access::Public)
                    .with_compact(true)
                    .with_comment(" Creates the case.")
                    .with_comment("")
                    .with_comment(format!(" @param {tag_number} the tag number"))
                    .with_comment(
                        " @throws IllegalArgumentException if the tag number is not from 1 to \
                         65535, or is known",
                    )
                    .with_semi(format!(
                        "{}.checkUnrecognized({tag_number})",
                        Self::CODEC_FIELD
                    )),
            )
            .with_function(
                self.gen_public_function("caseName", "String")
                    .with_annotation("Override")
                    .with_semi(format!("return Integer.toString(this.{tag_number})")),
            )
            .with_function(
                self.gen_public_function("isKnown", "boolean")
                    .with_annotation("Override")
                    .with_semi("return false"),
            )
            .with_function(
                self.gen_write_json_signature(file, locals)
                    .with_semi(format!("{writer}.value(this.{tag_number})")),
            )
    }
}
