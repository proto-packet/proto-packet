use crate::typescript::{Dialect, FileContext, Import, ScriptCode, ScriptExpr};
use crate::{Docs, GeneratedFile, value_type_decs};
use proto_packet_tree::{QualifiedName, TypeDec, WithTypeName};

/// The code of a type declaration.
struct TypeCode {
    /// The name in the code.
    name: String,

    /// The doc comment & the declaration of its type.
    declaration: String,

    /// The value beside its type.
    value: ValueCode,

    /// The forms of a struct, a message or a variant.
    forms: Option<FormsCode>,
}

/// The code of the forms of a type: its view, its ref, its buf & its mut.
#[derive(Default)]
pub(crate) struct FormsCode {
    /// The types, which typed code & declaration files have. (ex: the view interface)
    pub(crate) types: String,

    /// The values, which code files have. (ex: the ref class)
    pub(crate) values: String,

    /// The declarations of the values, which declaration files have.
    pub(crate) declarations: String,
}

/// The code of the client of a service.
pub(crate) struct ClientCode {
    /// The doc comment & the class, which code files have.
    pub(crate) class: String,

    /// The doc comment & the declaration of the class, which declaration files have.
    pub(crate) declaration: String,
}

/// The value beside the type of a type declaration.
enum ValueCode {
    /// The codec of a struct, a message, an enum or a variant, which has the name of its type.
    Codec {
        /// The type. (ex: `pp.Struct<Point, PointRef>`)
        codec_type: String,

        /// The declaration.
        codec: String,
    },

    /// The class that dispatches the calls of a service, & its client.
    Dispatcher {
        /// The name in the code. (ex: `GreeterService`)
        name: String,

        /// The lines of its doc comment.
        doc: Vec<String>,

        /// The type parameter of the context. (ex: `C`)
        context: String,

        /// The type of the implementation. (ex: `Greeter<C>`)
        implementation: String,

        /// The declaration.
        class: String,

        /// The client, which a service without calls doesn't have.
        client: Option<ClientCode>,
    },
}

impl FileContext<'_> {
    //! Files

    /// Generates the files of the schema file.
    ///
    /// # Note
    /// - In TypeScript, the file has the types & the codecs.
    /// - In JavaScript, the `.js` file has the codecs & the `.d.ts` file the types.
    /// - In the JSON types, the file has only the types of the JSON.
    pub(crate) fn gen_files(self) -> Vec<GeneratedFile> {
        if self.generator.is_json_types() {
            vec![self.gen_json_types_file()]
        } else {
            self.gen_code_files()
        }
    }

    /// Generates the file of the types of the JSON.
    fn gen_json_types_file(mut self) -> GeneratedFile {
        let mut types: ScriptCode = ScriptCode::default();
        for (index, type_dec) in value_type_decs(self.schema_file).enumerate() {
            if index > 0 {
                types.blank();
            }
            self.gen_json_type(&mut types, type_dec);
        }
        let mut code: ScriptCode = ScriptCode::default();
        if !self.imports.is_empty() {
            self.gen_imports(&mut code, true, true);
            code.blank();
        }
        let types: String = types.into();
        code.lines(types.as_str());
        self.file(self.generator.code_path(self.mod_path), code.into())
    }

    /// Generates the files of the types & the codecs.
    fn gen_code_files(mut self) -> Vec<GeneratedFile> {
        let types: Vec<TypeCode> = self
            .schema_file
            .type_decs()
            .iter()
            .map(|type_dec: &TypeDec| self.gen_type_code(type_dec))
            .collect();
        for type_dec in self.schema_file.type_decs() {
            if matches!(type_dec, TypeDec::Struct(_)) {
                let name: QualifiedName =
                    QualifiedName::from_parts(self.mod_path, type_dec.type_name());
                let deps: Vec<QualifiedName> = self.dependencies.types(&name).cloned().collect();
                for dep in deps {
                    self.dependency_checks.insert(dep);
                }
            }
        }
        let checks: Vec<(QualifiedName, String)> = self
            .dependency_checks
            .clone()
            .into_iter()
            .map(|dep: QualifiedName| {
                let alias: String = self.named_value(dep.to_ref());
                (dep, alias)
            })
            .collect();
        match self.generator.dialect() {
            Dialect::TypeScript => {
                let code: String = self.gen_code_file(types.as_slice(), checks.as_slice(), true);
                vec![self.file(self.generator.code_path(self.mod_path), code)]
            }
            Dialect::JavaScript => {
                let code: String = self.gen_code_file(types.as_slice(), checks.as_slice(), false);
                let declarations: String = self.gen_declaration_file(types.as_slice());
                vec![
                    self.file(self.generator.code_path(self.mod_path), code),
                    self.file(self.generator.declaration_path(self.mod_path), declarations),
                ]
            }
        }
    }

    /// Generates the code of the `type_dec`.
    ///
    /// # Note
    /// - The doc comment of a service has the type parameter of its context.
    fn gen_type_code(&mut self, type_dec: &TypeDec) -> TypeCode {
        let name: String = self.generator.type_name(type_dec);
        let mut declaration: ScriptCode = ScriptCode::default();
        if !matches!(type_dec, TypeDec::Service(_)) {
            declaration.docs(&Docs::of_type(type_dec));
        }
        let mut forms: Option<FormsCode> = None;
        let value: ValueCode = match type_dec {
            TypeDec::Struct(structure) => {
                self.gen_struct_type(&mut declaration, name.as_str(), structure);
                forms = Some(self.gen_struct_forms(name.as_str(), structure));
                let codec_type: String = self.codec_type(type_dec, name.as_str(), "Struct");
                let prefix: String = self.codec_prefix(name.as_str(), codec_type.as_str());
                let codec: String = self.gen_struct_codec(prefix.as_str(), structure);
                ValueCode::Codec { codec_type, codec }
            }
            TypeDec::Message(message) => {
                self.gen_message_type(&mut declaration, name.as_str(), message);
                forms = Some(self.gen_message_forms(name.as_str(), message));
                let codec_type: String = self.codec_type(type_dec, name.as_str(), "Message");
                let prefix: String = self.codec_prefix(name.as_str(), codec_type.as_str());
                let codec: String = self.gen_message_codec(prefix.as_str(), name.as_str(), message);
                ValueCode::Codec { codec_type, codec }
            }
            TypeDec::Enum(enumeration) => {
                self.gen_enum_type(&mut declaration, name.as_str(), enumeration);
                let codec_type: String = self.codec_type(type_dec, name.as_str(), "Enum");
                let prefix: String = self.codec_prefix(name.as_str(), codec_type.as_str());
                let codec: String = self.gen_enum_codec(prefix.as_str(), enumeration);
                ValueCode::Codec { codec_type, codec }
            }
            TypeDec::Variant(variant) => {
                self.gen_variant_type(&mut declaration, name.as_str(), variant);
                forms = Some(self.gen_variant_forms(name.as_str(), variant));
                let codec_type: String = self.codec_type(type_dec, name.as_str(), "Variant");
                let prefix: String = self.codec_prefix(name.as_str(), codec_type.as_str());
                let codec: String = self.gen_variant_codec(prefix.as_str(), name.as_str(), variant);
                ValueCode::Codec { codec_type, codec }
            }
            TypeDec::Service(service) => {
                let context: String = self.context_param(name.as_str(), service);
                let docs: Docs = Docs::of_type(type_dec);
                declaration.doc(&Self::service_doc(&docs, context.as_str(), service));
                self.gen_service_type(&mut declaration, name.as_str(), context.as_str(), service);
                ValueCode::Dispatcher {
                    name: self.generator.service_class_name(service),
                    doc: Self::service_class_doc(name.as_str(), service),
                    class: self.gen_service_class(name.as_str(), context.as_str(), service),
                    client: self.gen_service_client(name.as_str(), service),
                    implementation: Self::implementation_type(
                        name.as_str(),
                        context.as_str(),
                        service,
                    ),
                    context,
                }
            }
        };
        TypeCode {
            name,
            declaration: declaration.into(),
            value,
            forms,
        }
    }

    /// Gets the start of the declaration of the codec with the `name` & the `codec_type`.
    fn codec_prefix(&self, name: &str, codec_type: &str) -> String {
        if self.generator.dialect().is_typed() {
            format!("export const {name}: {codec_type} = ")
        } else {
            format!("export const {name} = ")
        }
    }

    /// Gets the type of the codec of the `type_dec` with the `name`, of the `kind` in the runtime.
    ///
    /// # Note
    /// - A struct & a message have their refs, & a variant its refs & its bufs.
    /// - (ex: `pp.Struct<Point, PointRef>` or `pp.Variant<Shape, ShapeRef, ShapeBuf>`)
    pub(crate) fn codec_type(&self, type_dec: &TypeDec, name: &str, kind: &str) -> String {
        let form = |suffix: &str| -> String { self.generator.form_name(type_dec, suffix) };
        match type_dec {
            TypeDec::Struct(_) | TypeDec::Message(_) => {
                format!("pp.{kind}<{name}, {}>", form("Ref"))
            }
            TypeDec::Variant(_) => format!("pp.{kind}<{name}, {}, {}>", form("Ref"), form("Buf")),
            TypeDec::Enum(_) | TypeDec::Service(_) => format!("pp.{kind}<{name}>"),
        }
    }

    /// Generates the code file of the `types`, with their declarations when `is_typed`.
    fn gen_code_file(
        &self,
        types: &[TypeCode],
        checks: &[(QualifiedName, String)],
        is_typed: bool,
    ) -> String {
        let mut code: ScriptCode = ScriptCode::default();
        code.line("import * as pp from 'proto-packet';");
        self.gen_imports(&mut code, is_typed, false);
        if !checks.is_empty() {
            code.blank();
            for (dep, alias) in checks {
                self.gen_dependency_check(&mut code, dep, alias.as_str());
            }
        }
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
            match &type_code.value {
                ValueCode::Codec { codec, .. } => {
                    if is_typed {
                        code.lines(type_code.declaration.as_str());
                        code.blank();
                        Self::codec_doc(&mut code, type_code);
                    } else {
                        code.lines(Self::doc_of(type_code.declaration.as_str()));
                    }
                    code.lines(codec.as_str());
                    if let Some(forms) = &type_code.forms {
                        if is_typed {
                            code.blank();
                            code.lines(forms.types.as_str());
                        }
                        code.blank();
                        code.lines(forms.values.as_str());
                    }
                }
                ValueCode::Dispatcher {
                    doc, class, client, ..
                } => {
                    if is_typed {
                        code.lines(type_code.declaration.as_str());
                        code.blank();
                    }
                    code.doc(doc.as_slice());
                    code.lines(class.as_str());
                    if let Some(client) = client {
                        code.blank();
                        code.lines(client.class.as_str());
                    }
                }
            }
        }
        code.into()
    }

    /// Generates the declaration file of the `types`.
    fn gen_declaration_file(&self, types: &[TypeCode]) -> String {
        let mut code: ScriptCode = ScriptCode::default();
        code.line("import type * as pp from 'proto-packet';");
        self.gen_imports(&mut code, true, true);
        for type_code in types {
            code.blank();
            code.lines(type_code.declaration.as_str());
            code.blank();
            match &type_code.value {
                ValueCode::Codec { codec_type, .. } => {
                    Self::codec_doc(&mut code, type_code);
                    let head: String = format!("export declare const {}: ", type_code.name);
                    code.annotated(head.as_str(), codec_type.as_str(), ";");
                    if let Some(forms) = &type_code.forms {
                        code.blank();
                        code.lines(forms.types.as_str());
                        code.blank();
                        code.lines(forms.declarations.as_str());
                    }
                }
                ValueCode::Dispatcher {
                    name,
                    doc,
                    context,
                    implementation,
                    client,
                    ..
                } => {
                    code.doc(doc.as_slice());
                    Self::gen_declared_service_class(
                        &mut code,
                        implementation.as_str(),
                        context.as_str(),
                        name,
                    );
                    if let Some(client) = client {
                        code.blank();
                        code.lines(client.declaration.as_str());
                    }
                }
            }
        }
        code.into()
    }

    /// Writes the layout check of the dependency type with the `name` & the `alias`.
    fn gen_dependency_check(&self, code: &mut ScriptCode, name: &QualifiedName, alias: &str) {
        let type_dec: &TypeDec = self
            .project
            .type_dec_with_name(name.to_ref())
            .expect("the project must be linked");
        let (size, kind): (String, Option<&str>) = match type_dec {
            TypeDec::Enum(_) => ("2".to_string(), Some("'enum'")),
            TypeDec::Variant(_) => ("-1".to_string(), Some("'variant'")),
            TypeDec::Struct(_) | TypeDec::Message(_) | TypeDec::Service(_) => {
                let size: String = self
                    .layout
                    .fixed_size(name.to_ref())
                    .map_or("-1".to_string(), |size: usize| size.to_string());
                (size, None)
            }
        };
        let quoted: String = format!("'{name}'");
        let mut args: Vec<&str> = vec![quoted.as_str(), alias, size.as_str()];
        if let Some(kind) = kind {
            args.push(kind);
        }
        let check: ScriptExpr = ScriptExpr::call("pp.checkDependency", args.as_slice());
        code.expr("", &check, ";");
    }

    /// Generates the imports of the types of other modules.
    ///
    /// # Note
    /// - A code file imports the values it uses, & the types too when it `is_typed`.
    /// - A name used only as a type has `type`, & an import of only types is an `import type`.
    /// - A declaration file has only types.
    fn gen_imports(&self, code: &mut ScriptCode, is_typed: bool, is_declaration: bool) {
        for (path, names) in &self.imports {
            let names: Vec<(&String, &Import)> = names
                .iter()
                .filter(|(_, import): &(&String, &Import)| {
                    if is_declaration {
                        import.is_type
                    } else if is_typed {
                        import.is_type || import.is_value
                    } else {
                        import.is_value
                    }
                })
                .collect();
            if names.is_empty() {
                continue;
            }
            let is_type_only: bool = is_declaration
                || names
                    .iter()
                    .all(|(_, import): &(&String, &Import)| !import.is_value);
            let names: Vec<String> = names
                .iter()
                .map(|(name, import): &(&String, &Import)| {
                    let modifier: &str = if !import.is_value && !is_type_only {
                        "type "
                    } else {
                        ""
                    };
                    if **name == import.alias {
                        format!("{modifier}{name}")
                    } else {
                        format!("{modifier}{name} as {}", import.alias)
                    }
                })
                .collect();
            let keyword: &str = if is_type_only {
                "import type "
            } else {
                "import "
            };
            let suffix: String = format!(" from '{path}';");
            code.object(keyword, names.as_slice(), suffix.as_str());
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
