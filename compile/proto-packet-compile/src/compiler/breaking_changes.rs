use crate::{CompileError, Compiler, FileChanges, Linked, SchemaSource};
use proto_packet_breaking::{BreakingChange, BreakingChecker};
use proto_packet_tree::{ModPath, ModPathRef};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

impl Compiler {
    //! Breaking Changes

    /// Finds the changes from the project in the `old` folder to the one in the `new` folder that
    /// break its data, with the `checker`. Returns the changes of each schema file with changes.
    ///
    /// # Note
    /// - A removed type is reported in the old schema file, & any other change in the new one.
    /// - The warnings of the projects aren't reported, since neither is compiled.
    pub fn breaking_changes(
        &self,
        old: &Path,
        new: &Path,
        checker: &BreakingChecker,
    ) -> Result<Vec<FileChanges>, CompileError> {
        let (old_paths, old_project, _): Linked = self.linked_folder(old)?;
        let (new_paths, new_project, _): Linked = self.linked_folder(new)?;
        let changes: Vec<BreakingChange> = checker.check(&old_project, &new_project);
        Ok(self.file_changes(&old_paths, &new_paths, changes))
    }

    /// Reads & links the project in the `source` folder.
    fn linked_folder(&self, source: &Path) -> Result<Linked, CompileError> {
        let schema_sources: Vec<SchemaSource> =
            self.project_reader().read_schema_sources(source)?;
        self.linked_project(schema_sources)
    }

    /// Gets the `changes` of each schema file with changes, with its path & its source.
    ///
    /// # Note
    /// - The `old_paths` & the `new_paths` are of the schema file of each mod path.
    fn file_changes(
        &self,
        old_paths: &BTreeMap<ModPath, PathBuf>,
        new_paths: &BTreeMap<ModPath, PathBuf>,
        changes: Vec<BreakingChange>,
    ) -> Vec<FileChanges> {
        let mut by_file: BTreeMap<PathBuf, Vec<BreakingChange>> = BTreeMap::default();
        for change in changes {
            let paths: &BTreeMap<ModPath, PathBuf> = match change {
                BreakingChange::TypeRemoved { .. } => old_paths,
                _ => new_paths,
            };
            let path: PathBuf = self.change_path(paths, &change);
            by_file.entry(path).or_default().push(change);
        }
        by_file
            .into_iter()
            .map(|(path, changes): (PathBuf, Vec<BreakingChange>)| {
                FileChanges::new(path.clone(), self.read_source(&path), changes)
            })
            .collect()
    }

    /// Gets the path of the schema file of the type of the `change`, from the `paths`.
    fn change_path(&self, paths: &BTreeMap<ModPath, PathBuf>, change: &BreakingChange) -> PathBuf {
        let mod_path: Option<ModPathRef<'_>> = change.name().mod_path();
        debug_assert!(
            mod_path.is_some(),
            "the type of a change must have a mod path"
        );

        mod_path
            .map(|mod_path: ModPathRef<'_>| self.file_path(paths, &mod_path.into_owned()))
            .unwrap_or_default()
    }
}
