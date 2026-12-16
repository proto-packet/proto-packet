use crate::{DependencySource, PackagesConfig, SchemaSource};
use std::path::{Path, PathBuf};

/// The schema files of a project that were read, with those of its dependencies.
#[must_use]
#[derive(Clone, Eq, PartialEq, Debug, Default)]
pub struct ProjectSource {
    schema_sources: Vec<SchemaSource>,
    config_path: Option<PathBuf>,
    packages: PackagesConfig,
    dependencies: Vec<DependencySource>,
}

impl From<Vec<SchemaSource>> for ProjectSource {
    fn from(schema_sources: Vec<SchemaSource>) -> Self {
        Self {
            schema_sources,
            config_path: None,
            packages: PackagesConfig::default(),
            dependencies: Vec::default(),
        }
    }
}

impl ProjectSource {
    //! Properties

    /// Gets the schema files of the project.
    pub fn schema_sources(&self) -> &[SchemaSource] {
        self.schema_sources.as_slice()
    }

    /// Takes the schema files of the project.
    pub(crate) fn take_schema_sources(&mut self) -> Vec<SchemaSource> {
        std::mem::take(&mut self.schema_sources)
    }
}

impl ProjectSource {
    //! Packages

    /// Takes the package of the generated code in each language that has one.
    pub(crate) fn take_packages(&mut self) -> PackagesConfig {
        std::mem::take(&mut self.packages)
    }

    /// Sets the `packages` of the config file. Returns the source itself.
    pub fn with_packages(mut self, packages: PackagesConfig) -> Self {
        self.packages = packages;
        self
    }
}

impl ProjectSource {
    //! Dependencies

    /// Gets the path of the config file, which lists the dependencies.
    pub fn config_path(&self) -> Option<&Path> {
        self.config_path.as_deref()
    }

    /// Gets the dependencies.
    pub fn dependencies(&self) -> &[DependencySource] {
        self.dependencies.as_slice()
    }

    /// Takes the dependencies.
    pub(crate) fn take_dependencies(&mut self) -> Vec<DependencySource> {
        std::mem::take(&mut self.dependencies)
    }

    /// Sets the `dependencies` the config file at the `config_path` lists. Returns the source itself.
    pub fn with_dependencies(
        mut self,
        config_path: PathBuf,
        dependencies: Vec<DependencySource>,
    ) -> Self {
        self.config_path = Some(config_path);
        self.dependencies = dependencies;
        self
    }
}
