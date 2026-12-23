use crate::java::{JavaFormat, JavaGenerator};
use crate::jvm::{JvmCodecs, JvmContext, JvmFile, JvmFileGenerator, JvmGenerator, JvmNames};
use crate::{Docs, GenError, GeneratedFile};
use code_gen::Statement;
use code_gen::java::{WithAnnotations, WithComments};
use proto_packet_tree::{ModPath, TypeDec};
use std::path::PathBuf;

impl JvmFileGenerator for JavaGenerator {
    /// Generates the files of the `type_dec` of the schema file with the `mod_path`.
    ///
    /// # Note
    /// - A service has the file of its interface and the file of its class that is a runtime
    ///   service.
    /// - A service with calls has the file of its client too.
    /// - A struct, a message or a variant has a file of each of its forms.
    fn gen_type_dec_files(
        &self,
        context: &JvmContext,
        mod_path: &ModPath,
        type_dec: &TypeDec,
    ) -> Result<Vec<GeneratedFile>, GenError> {
        let package: String = self.package_name(mod_path.to_ref());
        let mut file: JvmFile<'_> =
            JvmFile::new::<Self>(context, package.clone(), self.type_name(type_dec));
        let mut files: Vec<GeneratedFile> = Vec::default();
        for (form_file, code) in self.gen_forms(context, mod_path, type_dec)? {
            files.push(self.gen_file(mod_path, &form_file, code));
        }
        let code: String = match type_dec {
            TypeDec::Struct(structure) => {
                let checks: Vec<String> = self.gen_layout_checks(&file, mod_path, type_dec);
                let code: String = self
                    .gen_struct(&file, mod_path, type_dec, structure)?
                    .to_code();
                self.add_layout_checks(code, checks.as_slice())
            }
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
            TypeDec::Service(service) => {
                file.add_nested(Self::CONTEXT);
                let code: String = self
                    .gen_service(&file, mod_path, type_dec, service)?
                    .to_code();
                let mut class_file: JvmFile<'_> = JvmFile::new::<Self>(
                    context,
                    package.clone(),
                    self.service_class_name(service),
                );
                class_file.add_nested(Self::CONTEXT);
                let class_code: String = self
                    .gen_service_class(&class_file, mod_path, type_dec, service)?
                    .to_code();
                let mut files: Vec<GeneratedFile> = vec![
                    self.gen_file(mod_path, &file, code),
                    self.gen_file(mod_path, &class_file, class_code),
                ];
                if context.clients().has_client(service) {
                    let client_file: JvmFile<'_> =
                        JvmFile::new::<Self>(context, package, self.service_client_name(service));
                    let client_code: String = self
                        .gen_service_client(&client_file, mod_path, type_dec, service)?
                        .to_code();
                    files.push(self.gen_file(mod_path, &client_file, client_code));
                }
                return Ok(files);
            }
        };
        files.insert(0, self.gen_file(mod_path, &file, code));
        Ok(files)
    }
}

impl JavaGenerator {
    //! Files

    /// Generates the file of the `code` of the type of the `file`, in the schema file's package.
    ///
    /// # Note
    /// - The code is under the line that marks the file as generated, the package and the imports.
    /// - The file is as google-java-format formats it, so no build step formats it.
    fn gen_file(&self, mod_path: &ModPath, file: &JvmFile<'_>, code: String) -> GeneratedFile {
        let mut content: String = format!(
            "{}\n\npackage {};\n\n",
            GeneratedFile::marker_line("//"),
            file.package()
        );
        let code: String = JavaFormat::lines(code.as_str());
        let imports: String = JavaFormat::imports(file.imports(code.as_str()));
        if !imports.is_empty() {
            content.push_str(imports.as_str());
            content.push('\n');
        }
        content.push_str(code.as_str());
        let path: PathBuf = self
            .package_folder(mod_path.to_ref())
            .join(self.type_file_name(file.type_name()));
        GeneratedFile::new(path, content)
    }
}

impl JavaGenerator {
    //! Type Docs

    /// Adds the docs with the `tags` and the annotations of the `type_dec` to its `item`.
    ///
    /// # Note
    /// - A type that isn't deprecated but uses a deprecated type has the warnings suppressed.
    pub(crate) fn add_type_docs<I>(
        &self,
        file: &JvmFile<'_>,
        item: &mut I,
        type_dec: &TypeDec,
        tags: &[String],
    ) where
        I: WithComments + WithAnnotations,
    {
        let docs: Docs = Docs::of_type(type_dec);
        self.add_docs(item, &docs, tags);
        if !docs.is_deprecated() && file.uses_deprecated() {
            self.add_suppress_deprecation(item);
        }
    }

    /// Adds the annotation that suppresses the warnings of deprecated uses to the `item`.
    pub(crate) fn add_suppress_deprecation<I>(&self, item: &mut I)
    where
        I: WithAnnotations,
    {
        item.add_annotation("SuppressWarnings(\"deprecation\")");
    }
}
