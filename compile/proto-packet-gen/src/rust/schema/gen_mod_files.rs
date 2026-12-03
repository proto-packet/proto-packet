use crate::GeneratedFileQueue;
use crate::rust::{ModFile, RustGenerator};
use code_gen::{Block, Statement, WithStatements};
use proto_packet_tree::{ModPath, ModPathRef, Project, SchemaFile, TypeDec, WithDeprecated};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

impl RustGenerator {
    //! Mod Files

    /// Generates the `lib.rs` and `mod.rs` files of the `project`.
    ///
    /// # Note
    /// - Every module is a folder with a `mod.rs` file, starting with the root as `lib.rs`.
    /// - Every type declaration is a folder with a `mod.rs` file, in the folder of its module.
    /// - An enum & a service are one file, so they have no `mod.rs` file.
    pub(crate) fn gen_mod_files(&self, project: &Project, queue: &GeneratedFileQueue) {
        let lib_start: String = self.lib_start(project);
        for (folder, mod_file) in self.mod_files(project) {
            let path: PathBuf = self.mod_file_path(folder.as_path());
            let code: String = self.gen_mod_file(&mod_file).to_code();
            let code: String = if folder.as_os_str().is_empty() {
                format!("{lib_start}\n\n{code}")
            } else {
                code
            };
            queue.push(self.generated_file(path, code));
        }
    }

    /// Gets the start of the `lib.rs` file of the `project`.
    ///
    /// # Note
    /// - It names the version of the runtime the code needs, which is the version of the compiler.
    /// - A project with a deprecated element allows the `deprecated` lint, since its code uses it.
    /// - Code that uses the crate is still warned.
    fn lib_start(&self, project: &Project) -> String {
        let runtime: String = format!(
            "// It needs the runtime of the same version: proto-packet = \"{}\"",
            env!("CARGO_PKG_VERSION")
        );
        if self.is_any_deprecated(project) {
            format!("{runtime}\n\n#![allow(deprecated)]")
        } else {
            runtime
        }
    }

    /// Gets the mod file of each folder of the `project`.
    fn mod_files(&self, project: &Project) -> BTreeMap<PathBuf, ModFile> {
        let mut mod_files: BTreeMap<PathBuf, ModFile> = BTreeMap::default();
        for (mod_path, schema_file) in project.schema_files() {
            let folder: PathBuf = self.add_child_mods(&mut mod_files, mod_path.to_ref());
            self.add_type_dec_mods(&mut mod_files, folder.as_path(), schema_file);
        }
        mod_files
    }

    /// Adds each module of the `mod_path` to the mod file of its parent folder.
    ///
    /// Returns the folder of the module with the `mod_path`.
    fn add_child_mods(
        &self,
        mod_files: &mut BTreeMap<PathBuf, ModFile>,
        mod_path: ModPathRef<'_>,
    ) -> PathBuf {
        let mut folder: PathBuf = PathBuf::default();
        for mod_name in mod_path.mod_names() {
            let ident: String = self.mod_ident(mod_name.value());
            let child_folder: PathBuf = folder.join(self.mod_file_name(ident.as_str()));
            mod_files.entry(folder).or_default().add_child_mod(ident);
            folder = child_folder;
        }
        folder
    }

    /// Adds the module of each type declaration of the `schema_file` to the mod files.
    ///
    /// # Note
    /// - Each type is added to the mod file of the `folder`, & its forms to its own folder.
    fn add_type_dec_mods(
        &self,
        mod_files: &mut BTreeMap<PathBuf, ModFile>,
        folder: &Path,
        schema_file: &SchemaFile,
    ) {
        mod_files.entry(folder.to_path_buf()).or_default();
        for type_dec in schema_file.type_decs() {
            let ident: String = self.type_dec_mod_ident_of(type_dec);
            if let Some(type_dec_folder) = self.type_dec_folder(folder, type_dec) {
                let type_dec_mod_file: &mut ModFile = mod_files.entry(type_dec_folder).or_default();
                for file_ident in self.type_dec_file_mod_idents(type_dec) {
                    type_dec_mod_file.add_type_dec_mod(file_ident);
                }
            }
            mod_files
                .entry(folder.to_path_buf())
                .or_default()
                .add_type_dec_mod(ident);
        }
    }

    /// Gets the path of the mod file of the `folder`.
    fn mod_file_path(&self, folder: &Path) -> PathBuf {
        if folder.as_os_str().is_empty() {
            PathBuf::from("lib.rs")
        } else {
            folder.join("mod.rs")
        }
    }

    /// Generates the code of the `mod_file`.
    ///
    /// # Note
    /// - The compiler lints a child module with an uppercase letter.
    fn gen_mod_file(&self, mod_file: &ModFile) -> Block {
        let mut block: Block = Block::default();
        for ident in mod_file.type_dec_mods() {
            block.add_semi(format!("pub use {ident}::*"));
        }
        if !mod_file.type_dec_mods().is_empty() {
            block.add_empty_line();
        }
        for ident in mod_file.type_dec_mods() {
            block.add_semi(format!("mod {ident}"));
        }
        if !mod_file.type_dec_mods().is_empty() && !mod_file.child_mods().is_empty() {
            block.add_empty_line();
        }
        for ident in mod_file.child_mods() {
            if !self.is_snake_case(ident) {
                block.add_literal("#[allow(non_snake_case)]");
            }
            block.add_semi(format!("pub mod {ident}"));
        }
        block
    }
}

impl RustGenerator {
    //! Deprecated Elements

    /// Checks if a type declaration, a field, a case or a call of the `project` is deprecated.
    fn is_any_deprecated(&self, project: &Project) -> bool {
        project
            .schema_files()
            .flat_map(|(_, schema_file): (&ModPath, &SchemaFile)| schema_file.type_decs())
            .any(|type_dec: &TypeDec| {
                type_dec.is_deprecated() || self.has_deprecated_member(type_dec)
            })
    }

    /// Checks if a field, a case or a call of the `type_dec` is deprecated.
    fn has_deprecated_member(&self, type_dec: &TypeDec) -> bool {
        match type_dec {
            TypeDec::Struct(structure) => {
                structure.fields().iter().any(WithDeprecated::is_deprecated)
            }
            TypeDec::Message(message) => message.fields().iter().any(WithDeprecated::is_deprecated),
            TypeDec::Enum(enumeration) => enumeration
                .cases()
                .iter()
                .any(WithDeprecated::is_deprecated),
            TypeDec::Variant(variant) => variant.cases().iter().any(WithDeprecated::is_deprecated),
            TypeDec::Service(service) => service.calls().iter().any(WithDeprecated::is_deprecated),
        }
    }
}
