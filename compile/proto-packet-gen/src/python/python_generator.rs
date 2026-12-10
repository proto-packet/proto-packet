use crate::{
    ConfigChecker, GenError, GeneratedFileQueue, Generator, Language, ProjectLayout, ProjectLevels,
};
use proto_packet_tree::{LinkedProject, ModPathRef, SchemaFile};
use std::collections::BTreeSet;
use std::path::PathBuf;

/// A generator of Python code.
///
/// # Note
/// - The target folder is a package, with a module for each schema file.
/// - The generated code uses the `proto_packet` package. (see `dep/dep-python`)
#[must_use]
#[derive(Copy, Clone, Debug, Default)]
pub struct PythonGenerator;

impl PythonGenerator {
    //! Constants

    /// The language of the generator.
    pub(crate) const LANGUAGE: Language = Language::Python;
}

impl Generator for PythonGenerator {
    fn language(&self) -> Language {
        Self::LANGUAGE
    }

    fn check(&self, project: &LinkedProject) -> Result<(), GenError> {
        ConfigChecker::new(Self::LANGUAGE).check(project)?;
        self.check_names(project)
    }

    fn generate(
        &self,
        project: &LinkedProject,
        queue: &GeneratedFileQueue,
    ) -> Result<(), GenError> {
        self.check(project)?;
        let layout: ProjectLayout = ProjectLayout::new(project);
        let levels: ProjectLevels = ProjectLevels::new(project);
        let mut packages: BTreeSet<Vec<String>> = self.packages(project);
        for (mod_path, schema_file) in project.schema_files() {
            let names: Vec<String> = self.mod_file_names(mod_path.to_ref());
            let is_package: bool = packages.remove(&names);
            queue.push(self.gen_module(
                project,
                &layout,
                &levels,
                mod_path,
                schema_file,
                is_package,
            ));
        }
        for names in packages {
            queue.push(self.gen_package(&names));
        }
        Ok(())
    }

    fn type_paths(&self, mod_path: ModPathRef<'_>, _schema_file: &SchemaFile) -> Vec<PathBuf> {
        vec![
            self.module_path(mod_path, false),
            self.module_path(mod_path, true),
        ]
    }
}

impl PythonGenerator {
    //! Packages

    /// Gets the names of the folders of each package of the `project`, with the root package.
    ///
    /// # Note
    /// - A package is a module that other modules are in.
    fn packages(&self, project: &LinkedProject) -> BTreeSet<Vec<String>> {
        let mut packages: BTreeSet<Vec<String>> = BTreeSet::from([Vec::default()]);
        for (mod_path, _) in project.schema_files() {
            let names: Vec<String> = self.mod_file_names(mod_path.to_ref());
            for len in 1..names.len() {
                packages.insert(names[..len].to_vec());
            }
        }
        packages
    }
}
