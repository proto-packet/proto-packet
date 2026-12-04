use crate::GeneratedFileQueue;
use crate::rust::{Form, ProjectContext, RustGenerator};
use code_gen::{Block, Statement};
use proto_packet_tree::{LinkedProject, QualifiedName, QualifiedNameRef, TypeDec, WithTypeName};
use std::path::PathBuf;

impl RustGenerator {
    //! Type Dec Files

    /// Generates the type declaration files of the `project`.
    ///
    /// # Note
    /// - Every type declaration is a folder in the folder of its schema file's module.
    /// - The folder of a type declaration has a file for each of its forms.
    /// - An enum & a service are one file, in the folder of its schema file's module.
    pub(crate) fn gen_type_dec_files(&self, project: &LinkedProject, queue: &GeneratedFileQueue) {
        let project_context: ProjectContext = self.project_context(project);
        for (mod_path, schema_file) in project.schema_files() {
            let mod_folder: PathBuf = self.mod_folder(mod_path.to_ref());
            for type_dec in schema_file.type_decs() {
                let folder: PathBuf = self
                    .type_dec_folder(mod_folder.as_path(), type_dec)
                    .unwrap_or_else(|| mod_folder.clone());
                let name: QualifiedName =
                    QualifiedName::from_parts(mod_path.to_ref(), type_dec.type_name());
                for (ident, block) in self.gen_type_dec(&project_context, name.to_ref(), type_dec) {
                    let file_name: String = format!("{}.rs", self.mod_file_name(ident.as_str()));
                    queue.push(self.generated_file(folder.join(file_name), block.to_code()));
                }
            }
        }
    }

    /// Generates the code & the module identifier of each file of the `type_dec` with the `name`.
    fn gen_type_dec(
        &self,
        project_context: &ProjectContext,
        name: QualifiedNameRef<'_>,
        type_dec: &TypeDec,
    ) -> Vec<(String, Block)> {
        let type_name: &str = self.type_rust_name(type_dec);
        let forms: Vec<(Form, Block)> = match type_dec {
            TypeDec::Struct(structure) => self.gen_struct(project_context, name, structure),
            TypeDec::Message(message) => self.gen_message(project_context, name, message),
            TypeDec::Enum(enumeration) => self.gen_enum(enumeration),
            TypeDec::Variant(variant) => self.gen_variant(project_context, name, variant),
            TypeDec::Service(service) => self.gen_service(project_context, name, service),
        };
        forms
            .into_iter()
            .map(|(form, block): (Form, Block)| (self.form_mod_ident(type_name, form), block))
            .collect()
    }
}
