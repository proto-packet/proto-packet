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
        let ((old_paths, old_project, _), old_sources): (Linked, BTreeMap<PathBuf, String>) =
            self.linked_folder(old)?;
        let ((new_paths, new_project, _), new_sources): (Linked, BTreeMap<PathBuf, String>) =
            self.linked_folder(new)?;
        let changes: Vec<BreakingChange> = checker.check(&old_project, &new_project);
        Ok(self.file_changes(&old_paths, &old_sources, &new_paths, &new_sources, changes))
    }

    /// Reads and links the project in the `source` folder.
    fn linked_folder(
        &self,
        source: &Path,
    ) -> Result<(Linked, BTreeMap<PathBuf, String>), CompileError> {
        let schema_sources: Vec<SchemaSource> =
            self.project_reader().read_schema_sources(source)?;
        self.link_sources_with_text(schema_sources)
    }

    /// Gets the `changes` of each schema file with changes, with its path and its source.
    ///
    /// # Note
    /// - The `old_paths` and the `new_paths` are of the schema file of each mod path.
    fn file_changes(
        &self,
        old_paths: &BTreeMap<ModPath, PathBuf>,
        old_sources: &BTreeMap<PathBuf, String>,
        new_paths: &BTreeMap<ModPath, PathBuf>,
        new_sources: &BTreeMap<PathBuf, String>,
        changes: Vec<BreakingChange>,
    ) -> Vec<FileChanges> {
        let mut by_file: BTreeMap<PathBuf, (bool, Vec<BreakingChange>)> = BTreeMap::default();
        for change in changes {
            let is_old: bool = matches!(change, BreakingChange::TypeRemoved { .. });
            let paths: &BTreeMap<ModPath, PathBuf> = if is_old { old_paths } else { new_paths };
            let path: PathBuf = self.change_path(paths, &change);
            by_file
                .entry(path)
                .or_insert_with(|| (is_old, Vec::default()))
                .1
                .push(change);
        }
        by_file
            .into_iter()
            .map(
                |(path, (is_old, changes)): (PathBuf, (bool, Vec<BreakingChange>))| {
                    let sources: &BTreeMap<PathBuf, String> =
                        if is_old { old_sources } else { new_sources };
                    FileChanges::new(path.clone(), self.source_text(sources, &path), changes)
                },
            )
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
