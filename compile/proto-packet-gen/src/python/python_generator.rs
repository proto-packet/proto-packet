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
#[derive(Clone, Debug, Default)]
pub struct PythonGenerator {
    package: Option<String>,
}

impl PythonGenerator {
    //! Constants

    /// The language of the generator.
    pub(crate) const LANGUAGE: Language = Language::Python;
}

impl PythonGenerator {
    //! Package

    /// Gets the dotted package name of the target folder. (ex: `example.model`)
    pub fn package(&self) -> Option<&str> {
        self.package.as_deref()
    }

    /// Sets the `package`. Returns the generator itself. (see [Self::package])
    pub fn with_package(mut self, package: Option<String>) -> Self {
        self.package = package;
        self
    }

    /// Checks if the `package` is a dotted Python package name of non-keyword identifiers.
    #[must_use]
    pub fn is_package(package: &str) -> bool {
        !package.is_empty()
            && package.split('.').all(|segment: &str| {
                let mut chars = segment.chars();
                let starts_valid: bool = chars
                    .next()
                    .is_some_and(|c: char| c.is_ascii_alphabetic() || c == '_');
                starts_valid
                    && chars.all(|c: char| c.is_ascii_alphanumeric() || c == '_')
                    && !Self::KEYWORDS.contains(&segment)
            })
    }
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
