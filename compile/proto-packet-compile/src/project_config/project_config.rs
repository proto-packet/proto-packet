use crate::{DependencyConfig, PackagesConfig, RustConfig};
use serde::{Deserialize, Serialize};
use serde_norway::Error;
use std::path::{Path, PathBuf};

/// The config of a project, from the config file in its root folder.
///
/// # Note
/// - The config file is YAML. (ex: `packet.yml`)
#[must_use]
#[derive(Clone, Eq, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProjectConfig {
    #[serde(default)]
    packages: PackagesConfig,
    #[serde(default)]
    rust: RustConfig,
    #[serde(default)]
    dependencies: Vec<DependencyConfig>,
}

impl ProjectConfig {
    //! Constants

    /// The names a config file can have.
    pub const FILE_NAMES: [&'static str; 2] = ["packet.yml", "packet.yaml"];
}

impl ProjectConfig {
    //! Construction

    /// Sets the `dependencies`. Returns the config itself.
    pub fn with_dependencies(mut self, dependencies: Vec<DependencyConfig>) -> Self {
        self.dependencies = dependencies;
        self
    }
}

impl ProjectConfig {
    //! Properties

    /// Gets the package of the generated code in each language that has one.
    pub const fn packages(&self) -> &PackagesConfig {
        &self.packages
    }

    /// Gets the config of the generated Rust code.
    pub const fn rust(&self) -> &RustConfig {
        &self.rust
    }

    /// Gets the dependencies.
    pub fn dependencies(&self) -> &[DependencyConfig] {
        self.dependencies.as_slice()
    }
}

impl ProjectConfig {
    //! Config Files

    /// Gets the path of each config file in the `folder`.
    ///
    /// # Note
    /// - A project has at most one, so more than one is an error when it is read.
    pub fn file_paths(folder: &Path) -> Vec<PathBuf> {
        Self::FILE_NAMES
            .iter()
            .map(|name: &&str| folder.join(name))
            .filter(|path: &PathBuf| path.is_file())
            .collect()
    }
}

impl ProjectConfig {
    //! YAML

    /// Parses the config from the `yaml` text of its file.
    ///
    /// # Note
    /// - A file without values is the default config.
    pub fn from_yaml(yaml: &str) -> Result<Self, Error> {
        let config: Option<Self> = serde_norway::from_str(yaml)?;
        Ok(config.unwrap_or_default())
    }

    /// Converts the config to the YAML text of a config file.
    pub fn to_yaml(&self) -> Result<String, Error> {
        serde_norway::to_string(self)
    }
}
