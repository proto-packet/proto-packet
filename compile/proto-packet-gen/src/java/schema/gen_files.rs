use crate::java::{JavaFile, JavaGenerator};
use crate::jvm::{JvmContext, JvmGenerator};
use crate::{Docs, GenError, GeneratedFile, GeneratedFileQueue, NameErrors};
use code_gen::Statement;
use code_gen::java::{WithAnnotations, WithComments};
use proto_packet_tree::{LinkedProject, ModPath, ModPathRef, TypeDec, WithTypeName};
use std::path::PathBuf;

impl JavaGenerator {
    //! Checks

    /// Checks that the names of the `project` make Java names that don't conflict.
    ///
    /// # Note
    /// - A service has no file, so it has no name.
    pub(crate) fn check_names(&self, project: &LinkedProject) -> Result<(), GenError> {
        let context: JvmContext = JvmContext::new(self, project);
        for (mod_path, schema_file) in project.schema_files() {
            let type_decs: Vec<&TypeDec> = schema_file
                .type_decs()
                .iter()
                .filter(|type_dec: &&TypeDec| !matches!(type_dec, TypeDec::Service(_)))
                .collect();
            let errors: NameErrors<'_> = NameErrors::new(Self::LANGUAGE, mod_path);
            errors.check_types(
                type_decs
                    .iter()
                    .map(|type_dec: &&TypeDec| (type_dec.type_name(), self.type_name(*type_dec))),
            )?;
            errors.check_type_files(type_decs.iter().map(|type_dec: &&TypeDec| {
                (type_dec.type_name(), self.type_dec_file_name(type_dec))
            }))?;
            for type_dec in type_decs {
                self.check_member_names(&context, mod_path, type_dec)?;
            }
        }
        Ok(())
    }

    /// Checks that the members of the `type_dec` make Java names that don't conflict.
    fn check_member_names(
        &self,
        context: &JvmContext,
        mod_path: &ModPath,
        type_dec: &TypeDec,
    ) -> Result<(), GenError> {
        match type_dec {
            TypeDec::Struct(structure) => {
                self.struct_fields(context, mod_path, structure)?;
            }
            TypeDec::Message(message) => {
                self.message_fields(context, mod_path, message)?;
            }
            TypeDec::Enum(enumeration) => {
                self.enum_case_names(mod_path, type_dec, enumeration.cases())?;
            }
            TypeDec::Variant(variant) => {
                self.variant_case_names(mod_path, type_dec, variant.cases())?;
            }
            TypeDec::Service(_) => {}
        }
        Ok(())
    }
}

impl JavaGenerator {
    //! Files

    /// Generates the file of each type of the `project` onto the `queue`.
    ///
    /// # Note
    /// - A service has no file, since the Java target has no services yet.
    pub(crate) fn gen_files(
        &self,
        project: &LinkedProject,
        queue: &GeneratedFileQueue,
    ) -> Result<(), GenError> {
        let context: JvmContext = JvmContext::new(self, project);
        for (mod_path, schema_file) in project.schema_files() {
            for type_dec in schema_file.type_decs() {
                if let Some(file) = self.gen_type_dec_file(&context, mod_path, type_dec)? {
                    queue.push(file);
                }
            }
        }
        Ok(())
    }

    /// Generates the file of the `type_dec` of the schema file with the `mod_path`.
    fn gen_type_dec_file(
        &self,
        context: &JvmContext,
        mod_path: &ModPath,
        type_dec: &TypeDec,
    ) -> Result<Option<GeneratedFile>, GenError> {
        let package: String = self.package_name(mod_path.to_ref());
        let mut file: JavaFile = JavaFile::new(context, package, self.type_name(type_dec));
        let code: String = match type_dec {
            TypeDec::Struct(structure) => self
                .gen_struct(&file, mod_path, type_dec, structure)?
                .to_code(),
            TypeDec::Message(message) => self
                .gen_message(&file, mod_path, type_dec, message)?
                .to_code(),
            TypeDec::Enum(enumeration) => {
                file.add_nested(Self::KNOWN);
                file.add_nested(Self::UNRECOGNIZED);
                self.gen_enum(&file, mod_path, type_dec, enumeration)?
                    .to_code()
            }
            TypeDec::Variant(variant) => {
                for name in self.variant_case_names(mod_path, type_dec, variant.cases())? {
                    file.add_nested(name.as_str());
                }
                file.add_nested(Self::UNRECOGNIZED);
                self.gen_variant(&file, mod_path, type_dec, variant)?
                    .to_code()
            }
            TypeDec::Service(_) => return Ok(None),
        };
        let mut content: String = format!("package {};\n\n", file.package());
        let imports: Vec<String> = file.imports();
        for import in &imports {
            content.push_str(format!("import {import};\n").as_str());
        }
        if !imports.is_empty() {
            content.push('\n');
        }
        content.push_str(code.as_str());
        let path: PathBuf = self.type_dec_path(mod_path.to_ref(), type_dec);
        Ok(Some(self.generated_file(path, content)))
    }

    /// Creates the generated file at the `path` with the `code`.
    ///
    /// # Note
    /// - The code is under the line that marks the file as generated.
    fn generated_file(&self, path: PathBuf, code: String) -> GeneratedFile {
        let content: String = format!("{}\n\n{code}", GeneratedFile::marker_line("//"));
        GeneratedFile::new(path, content)
    }

    /// Gets the path of the file of the `type_dec` of the schema file with the `mod_path`.
    pub(crate) fn type_dec_path(&self, mod_path: ModPathRef<'_>, type_dec: &TypeDec) -> PathBuf {
        self.package_folder(mod_path)
            .join(self.type_dec_file_name(type_dec))
    }
}

impl JavaGenerator {
    //! Type Docs

    /// Adds the docs & the annotations of the `type_dec` to its `item`.
    ///
    /// # Note
    /// - A type that isn't deprecated but uses a deprecated type has the warnings suppressed.
    pub(crate) fn add_type_docs<I>(&self, file: &JavaFile, item: &mut I, type_dec: &TypeDec)
    where
        I: WithComments + WithAnnotations,
    {
        let docs: Docs = Docs::of_type(type_dec);
        self.add_docs(item, &docs);
        if !docs.is_deprecated() && file.uses_deprecated() {
            item.add_annotation("SuppressWarnings(\"deprecation\")");
        }
    }
}
