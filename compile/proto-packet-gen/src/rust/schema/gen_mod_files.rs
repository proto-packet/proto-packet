use crate::GeneratedFileQueue;
use crate::rust::{ModFile, ProjectContext, RustGenerator};
use code_gen::{Block, Statement, WithStatements};
use proto_packet_tree::{LinkedProject, ModPathRef, Project, SchemaFile, WithDeprecated};
use std::collections::BTreeMap;
use std::ffi::OsStr;
use std::path::{Path, PathBuf};

impl RustGenerator {
    //! Mod Files

    /// Generates the `lib.rs` file and the `mod.rs` file of each module of the `project`.
    ///
    /// # Note
    /// - Every module is a folder with a `mod.rs` file, starting with the root as `lib.rs`.
    /// - The `mod.rs` file of a type declaration's folder is generated with the files in it.
    /// - The `lib.rs` file has the checks of the types of the dependencies.
    pub(crate) fn gen_mod_files(
        &self,
        project_context: &ProjectContext,
        project: &LinkedProject,
        queue: &GeneratedFileQueue,
    ) {
        let lib_start: String = self.lib_start();
        let lib_end: String = self
            .gen_dependency_checks(project_context, project)
            .map(|checks: String| format!("\n{checks}\n"))
            .unwrap_or_default();
        for (folder, mod_file) in self.mod_files(project) {
            let path: PathBuf = self.mod_file_path(folder.as_path());
            let folder_name: Option<&str> = folder.file_name().and_then(OsStr::to_str);
            let code: String = self.gen_mod_file(folder_name, &mod_file).to_code();
            let code: String = if folder.as_os_str().is_empty() {
                format!("{lib_start}\n\n{code}{lib_end}")
            } else {
                code
            };
            queue.push(self.generated_file(path, code));
        }
    }

    /// Gets the start of the `lib.rs` file.
    ///
    /// # Note
    /// - It names the version of the runtime the code needs, which is the version of the compiler.
    fn lib_start(&self) -> String {
        format!(
            "// It needs the runtime of the same version: proto-packet = \"{}\"",
            env!("CARGO_PKG_VERSION")
        )
    }

    /// Gets the mod file of the folder of each module of the `project`.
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

    /// Adds the module of each type declaration of the `schema_file` to the mod file of `folder`.
    fn add_type_dec_mods(
        &self,
        mod_files: &mut BTreeMap<PathBuf, ModFile>,
        folder: &Path,
        schema_file: &SchemaFile,
    ) {
        let mod_file: &mut ModFile = mod_files.entry(folder.to_path_buf()).or_default();
        for type_dec in schema_file.type_decs() {
            mod_file.add_type_dec_mod(
                self.type_dec_mod_ident_of(type_dec),
                type_dec.is_deprecated(),
            );
        }
    }

    /// Gets the path of the mod file of the `folder`.
    pub(crate) fn mod_file_path(&self, folder: &Path) -> PathBuf {
        if folder.as_os_str().is_empty() {
            PathBuf::from("lib.rs")
        } else {
            folder.join("mod.rs")
        }
    }

    /// Generates the code of the `mod_file` inside the module named `folder_name`.
    ///
    /// # Note
    /// - The compiler lints a child module with an uppercase letter.
    /// - A module with the same name as its parent module allows `clippy::module_inception`.
    pub(crate) fn gen_mod_file(&self, folder_name: Option<&str>, mod_file: &ModFile) -> Block {
        let mut block: Block = Block::default();
        for ident in mod_file.type_dec_mods() {
            if mod_file.is_deprecated_type_dec_mod(ident.as_str()) {
                block.add_literal("#[allow(deprecated)]");
            }
            block.add_semi(format!("pub use {ident}::*"));
        }
        if !mod_file.type_dec_mods().is_empty() {
            block.add_empty_line();
        }
        for ident in mod_file.type_dec_mods() {
            if folder_name == Some(self.mod_file_name(ident.as_str())) {
                block.add_literal("#[allow(clippy::module_inception)]");
            }
            block.add_semi(format!("mod {ident}"));
        }
        if !mod_file.type_dec_mods().is_empty() && !mod_file.child_mods().is_empty() {
            block.add_empty_line();
        }
        for ident in mod_file.child_mods() {
            let mut allows: Vec<&str> = Vec::default();
            if !self.is_snake_case(ident) {
                allows.push("non_snake_case");
            }
            if folder_name == Some(self.mod_file_name(ident.as_str())) {
                allows.push("clippy::module_inception");
            }
            if !allows.is_empty() {
                block.add_literal(format!("#[allow({})]", allows.join(", ")));
            }
            block.add_semi(format!("pub mod {ident}"));
        }
        block
    }
}
