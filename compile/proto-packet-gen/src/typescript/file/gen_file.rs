use crate::typescript::{Dialect, FileContext, ScriptCode, ScriptExpr};
use crate::{Docs, GeneratedFile};
use proto_packet_tree::TypeDec;

/// The code of a type declaration.
struct TypeCode {
    /// The name in the code.
    name: String,

    /// The name of its kind in the runtime. (ex: `Struct`)
    kind: &'static str,

    /// The doc comment & the declaration of its type.
    declaration: String,

    /// The declaration of its codec.
    codec: String,
}

impl FileContext<'_> {
    //! Files

    /// Generates the files of the schema file.
    ///
    /// # Note
    /// - In TypeScript, the file has the types & the codecs.
    /// - In JavaScript, the `.js` file has the codecs & the `.d.ts` file the types.
    pub(crate) fn gen_files(mut self) -> Vec<GeneratedFile> {
        let types: Vec<TypeCode> = self
            .schema_file
            .type_decs()
            .iter()
            .filter_map(|type_dec: &TypeDec| self.gen_type_code(type_dec))
            .collect();
        match self.generator.dialect() {
            Dialect::TypeScript => {
                let code: String = self.gen_code_file(types.as_slice(), true);
                vec![self.file(self.generator.code_path(self.mod_path), code)]
            }
            Dialect::JavaScript => {
                let code: String = self.gen_code_file(types.as_slice(), false);
                let declarations: String = self.gen_declaration_file(types.as_slice());
                vec![
                    self.file(self.generator.code_path(self.mod_path), code),
                    self.file(self.generator.declaration_path(self.mod_path), declarations),
                ]
            }
        }
    }

    /// Generates the code of the `type_dec`, or `None` for a service.
    fn gen_type_code(&mut self, type_dec: &TypeDec) -> Option<TypeCode> {
        let kind: &'static str = match type_dec {
            TypeDec::Struct(_) => "Struct",
            TypeDec::Message(_) => "Message",
            TypeDec::Enum(_) => "Enum",
            TypeDec::Variant(_) => "Variant",
            TypeDec::Service(_) => return None,
        };
        let name: String = self.generator.type_name(type_dec);
        let mut declaration: ScriptCode = ScriptCode::default();
        declaration.docs(&Docs::of_type(type_dec));
        let prefix: String = if self.generator.dialect().is_typed() {
            format!("export const {name}: pp.{kind}<{name}> = ")
        } else {
            format!("export const {name} = ")
        };
        let prefix: &str = prefix.as_str();
        let codec: String = match type_dec {
            TypeDec::Struct(structure) => {
                self.gen_struct_type(&mut declaration, name.as_str(), structure);
                self.gen_struct_codec(prefix, structure)
            }
            TypeDec::Message(message) => {
                self.gen_message_type(&mut declaration, name.as_str(), message);
                self.gen_message_codec(prefix, name.as_str(), message)
            }
            TypeDec::Enum(enumeration) => {
                self.gen_enum_type(&mut declaration, name.as_str(), enumeration);
                self.gen_enum_codec(prefix, enumeration)
            }
            TypeDec::Variant(variant) => {
                self.gen_variant_type(&mut declaration, name.as_str(), variant);
                self.gen_variant_codec(prefix, name.as_str(), variant)
            }
            TypeDec::Service(_) => return None,
        };
        Some(TypeCode {
            name,
            kind,
            declaration: declaration.into(),
            codec,
        })
    }

    /// Generates the code file of the `types`, with their declarations when `is_typed`.
    fn gen_code_file(&self, types: &[TypeCode], is_typed: bool) -> String {
        let mut code: ScriptCode = ScriptCode::default();
        code.line("import * as pp from 'proto-packet';");
        self.gen_imports(&mut code, "import");
        if !self.codecs.is_empty() {
            code.blank();
            for (name, callee, args) in &self.codecs {
                let args: Vec<ScriptExpr> = args.iter().cloned().map(ScriptExpr::Text).collect();
                let codec: ScriptExpr = ScriptExpr::Call(callee.to_string(), args);
                code.assign(format!("const {name} = ").as_str(), &codec, ";");
            }
        }
        for type_code in types {
            code.blank();
            if is_typed {
                code.lines(type_code.declaration.as_str());
                code.blank();
                Self::codec_doc(&mut code, type_code);
            } else {
                code.lines(Self::doc_of(type_code.declaration.as_str()));
            }
            code.lines(type_code.codec.as_str());
        }
        code.into()
    }

    /// Generates the declaration file of the `types`.
    fn gen_declaration_file(&self, types: &[TypeCode]) -> String {
        let mut code: ScriptCode = ScriptCode::default();
        code.line("import type * as pp from 'proto-packet';");
        self.gen_imports(&mut code, "import type");
        for type_code in types {
            code.blank();
            code.lines(type_code.declaration.as_str());
            code.blank();
            Self::codec_doc(&mut code, type_code);
            code.line(format!(
                "export declare const {0}: pp.{1}<{0}>;",
                type_code.name, type_code.kind
            ));
        }
        code.into()
    }

    /// Generates the imports of the types of other modules, with the `keyword`. (ex: `import type`)
    fn gen_imports(&self, code: &mut ScriptCode, keyword: &str) {
        for (path, names) in &self.imports {
            let names: Vec<String> = names
                .iter()
                .map(|(name, alias): (&String, &String)| {
                    if name == alias {
                        name.clone()
                    } else {
                        format!("{name} as {alias}")
                    }
                })
                .collect();
            let suffix: String = format!(" from '{path}';");
            code.object(
                format!("{keyword} ").as_str(),
                names.as_slice(),
                suffix.as_str(),
            );
        }
    }

    /// Writes the doc comment of the codec of the type of the `type_code`.
    fn codec_doc(code: &mut ScriptCode, type_code: &TypeCode) {
        code.line(format!(
            "/** The codec of {{@link {}}}, with its binary & JSON functions. */",
            type_code.name
        ));
    }

    /// Gets the doc comment at the start of the `declaration`.
    fn doc_of(declaration: &str) -> &str {
        match declaration.find("*/\n") {
            Some(end) if declaration.starts_with("/**") => &declaration[..end + 3],
            _ => "",
        }
    }

    /// Creates the generated file with the `path` & the `code`.
    fn file(&self, path: std::path::PathBuf, code: String) -> GeneratedFile {
        let content: String = format!("{}\n\n{code}", GeneratedFile::marker_line("//"));
        GeneratedFile::new(path, content)
    }
}
