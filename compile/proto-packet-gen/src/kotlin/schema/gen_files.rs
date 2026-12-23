use crate::jvm::{JvmCodecs, JvmContext, JvmFile, JvmFileGenerator, JvmGenerator, JvmNames};
use crate::kotlin::KotlinGenerator;
use crate::{GenError, GeneratedFile};
use code_gen::Statement;
use proto_packet_tree::{ModPath, TypeDec};
use std::path::PathBuf;

impl JvmFileGenerator for KotlinGenerator {
    /// Generates the files of the `type_dec` of the schema file with the `mod_path`.
    ///
    /// # Note
    /// - Every class has a companion object, which hides a type named `Companion`.
    /// - A struct, a message or a variant has the files of its forms too.
    /// - A service has the file of its interface and the file of its class that is a runtime
    ///   service.
    /// - A service with calls has the file of its client too.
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
                file.add_nested(Self::COMPANION);
                let checks: Vec<String> = self.gen_layout_checks(&file, mod_path, type_dec);
                let code: String = self
                    .gen_struct(&file, mod_path, type_dec, structure)?
                    .to_code();
                self.add_layout_checks(code, checks.as_slice())
            }
            TypeDec::Message(message) => {
                file.add_nested(Self::COMPANION);
                self.gen_message(&file, mod_path, type_dec, message)?
                    .to_code()
            }
            TypeDec::Enum(enumeration) => {
                file.add_nested(Self::COMPANION);
                file.add_nested(Self::KNOWN);
                file.add_nested(Self::UNRECOGNIZED);
                self.gen_enum(&file, mod_path, type_dec, enumeration)?
                    .to_code()
            }
            TypeDec::Variant(variant) => {
                file.add_nested(Self::COMPANION);
                for name in self.variant_case_names(mod_path, type_dec, variant.cases())? {
                    file.add_nested(name.as_str());
                }
                file.add_nested(Self::UNRECOGNIZED);
                file.add_nested(Self::CODECS);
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
                class_file.add_nested(Self::COMPANION);
                class_file.add_nested(Self::CONTEXT);
                let class_code: String = self
                    .gen_service_class(&class_file, mod_path, type_dec, service)?
                    .to_code();
                let mut files: Vec<GeneratedFile> = vec![
                    self.gen_file(mod_path, &file, code),
                    self.gen_file(mod_path, &class_file, class_code),
                ];
                if context.clients().has_client(service) {
                    let mut client_file: JvmFile<'_> =
                        JvmFile::new::<Self>(context, package, self.service_client_name(service));
                    client_file.add_nested(Self::COMPANION);
                    let client_code: String = self
                        .gen_service_client(&client_file, mod_path, type_dec, service)?
                        .to_code();
                    files.push(self.gen_file(mod_path, &client_file, client_code));
                }
                return Ok(files);
            }
        };
        files.push(self.gen_file(mod_path, &file, code));
        Ok(files)
    }
}

impl KotlinGenerator {
    //! Files

    /// Generates the file of the `code` of the type of the `file`, in the schema file's package.
    ///
    /// # Note
    /// - The code is under the line that marks the file as generated, the package and the imports.
    fn gen_file(&self, mod_path: &ModPath, file: &JvmFile<'_>, code: String) -> GeneratedFile {
        let mut content: String = format!(
            "{}\n\npackage {}\n\n",
            GeneratedFile::marker_line("//"),
            file.package()
        );
        let imports: Vec<String> = file.imports(code.as_str());
        for import in &imports {
            content.push_str(format!("import {import}\n").as_str());
        }
        if !imports.is_empty() {
            content.push('\n');
        }
        content.push_str(code.as_str());
        let path: PathBuf = self
            .package_folder(mod_path.to_ref())
            .join(self.type_file_name(file.type_name()));
        GeneratedFile::new(path, content)
    }
}
