use crate::rust::{Form, ModFile, ProjectContext, RustGenerator};
use crate::{GeneratedFile, GeneratedFileQueue, has_deprecated_member, used_services, used_types};
use code_gen::{Block, Statement};
use proto_packet_tree::{
    LinkedProject, QualifiedName, QualifiedNameRef, TypeDec, TypeTag, WithDeprecated, WithTypeName,
};
use std::collections::BTreeSet;
use std::ffi::OsStr;
use std::path::{Path, PathBuf};

impl RustGenerator {
    //! Type Dec Files

    /// Generates the type declaration files of the `project`.
    ///
    /// # Note
    /// - Every type declaration is a folder in the folder of its schema file's module.
    /// - The folder of a type declaration has a file for each of its forms, and a `mod.rs` file.
    /// - An enum and a service are one file, in the folder of its schema file's module.
    pub(crate) fn gen_type_dec_files(
        &self,
        project_context: &ProjectContext,
        project: &LinkedProject,
        queue: &GeneratedFileQueue,
    ) {
        let deprecated_types: BTreeSet<QualifiedName> = project
            .all_type_decs()
            .filter(|(_, type_dec): &(QualifiedName, &TypeDec)| type_dec.is_deprecated())
            .map(|(name, _): (QualifiedName, &TypeDec)| name)
            .collect();
        for (mod_path, schema_file) in project.schema_files() {
            let mod_folder: PathBuf = self.mod_folder(mod_path.to_ref());
            for type_dec in schema_file.type_decs() {
                let name: QualifiedName =
                    QualifiedName::from_parts(mod_path.to_ref(), type_dec.type_name());
                let files: Vec<(String, Block)> =
                    self.gen_type_dec(project_context, name.to_ref(), type_dec);
                let allow_deprecated: bool = self.touches_deprecated(&deprecated_types, type_dec);
                match self.type_dec_folder(mod_folder.as_path(), type_dec) {
                    Some(folder) => {
                        queue.push(self.gen_type_dec_mod_file(
                            folder.as_path(),
                            &files,
                            type_dec.is_deprecated(),
                        ));
                        self.push_type_dec_files(queue, folder.as_path(), files, allow_deprecated);
                    }
                    None => self.push_type_dec_files(
                        queue,
                        mod_folder.as_path(),
                        files,
                        allow_deprecated,
                    ),
                }
            }
        }
    }

    /// Generates the `mod.rs` file of the type declaration `folder`, with a module for each file.
    fn gen_type_dec_mod_file(
        &self,
        folder: &Path,
        files: &[(String, Block)],
        is_deprecated: bool,
    ) -> GeneratedFile {
        let mut mod_file: ModFile = ModFile::default();
        for (ident, _) in files {
            mod_file.add_type_dec_mod(ident.clone(), is_deprecated);
        }
        let folder_name: Option<&str> = folder.file_name().and_then(OsStr::to_str);
        let code: String = self.gen_mod_file(folder_name, &mod_file).to_code();
        self.generated_file(self.mod_file_path(folder), code)
    }

    /// Pushes each of the `files` of a type declaration onto the `queue`, in the `folder`.
    fn push_type_dec_files(
        &self,
        queue: &GeneratedFileQueue,
        folder: &Path,
        files: Vec<(String, Block)>,
        allow_deprecated: bool,
    ) {
        for (ident, block) in files {
            let file_name: String = format!("{}.rs", self.mod_file_name(ident.as_str()));
            let code: String = if allow_deprecated {
                format!("#![allow(deprecated)]\n\n{}", block.to_code())
            } else {
                block.to_code()
            };
            queue.push(self.generated_file(folder.join(file_name), code));
        }
    }

    /// Checks if the `type_dec` is deprecated, has a deprecated member, or references a deprecated type.
    fn touches_deprecated(
        &self,
        deprecated_types: &BTreeSet<QualifiedName>,
        type_dec: &TypeDec,
    ) -> bool {
        fn tag_uses_deprecated(deprecated_types: &BTreeSet<QualifiedName>, tag: &TypeTag) -> bool {
            match tag {
                TypeTag::Named(name) => deprecated_types.contains(name),
                TypeTag::List { base }
                | TypeTag::Array { base, .. }
                | TypeTag::Set { base }
                | TypeTag::Option { base } => tag_uses_deprecated(deprecated_types, base),
                TypeTag::Map { key, value } => {
                    tag_uses_deprecated(deprecated_types, key)
                        || tag_uses_deprecated(deprecated_types, value)
                }
                _ => false,
            }
        }
        type_dec.is_deprecated()
            || has_deprecated_member(type_dec)
            || used_types(type_dec)
                .into_iter()
                .any(|tag: &TypeTag| tag_uses_deprecated(deprecated_types, tag))
            || used_services(type_dec)
                .into_iter()
                .any(|name: &QualifiedName| deprecated_types.contains(name))
    }

    /// Generates the code and the module identifier of each file of the `type_dec` with the `name`.
    fn gen_type_dec(
        &self,
        project_context: &ProjectContext,
        name: QualifiedNameRef<'_>,
        type_dec: &TypeDec,
    ) -> Vec<(String, Block)> {
        let type_name: &str = Self::LANGUAGE.type_name(type_dec);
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
