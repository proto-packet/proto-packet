use crate::{DependencyFrom, GitCache, normalize_path};
use proto_packet_tree::ModName;
use serde::de::Error;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::path::{Path, PathBuf};

/// The config of a dependency of a project.
#[must_use]
#[derive(Clone, Eq, PartialEq, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DependencyConfig {
    #[serde(
        rename = "mod",
        serialize_with = "serialize_mount",
        deserialize_with = "deserialize_mount"
    )]
    mount: ModName,
    from: DependencyFrom,
}

impl DependencyConfig {
    //! Properties

    /// Gets the mod the dependency is mounted on.
    pub const fn mount(&self) -> &ModName {
        &self.mount
    }

    /// Gets where the dependency is from.
    pub const fn from(&self) -> &DependencyFrom {
        &self.from
    }

    /// Sets where the dependency is `from`. Returns the config itself.
    pub fn with_from(mut self, from: DependencyFrom) -> Self {
        self.from = from;
        self
    }
}

impl DependencyConfig {
    //! Folder

    /// Gets the root folder of the dependency of the project in the `root` folder.
    ///
    /// # Note
    /// - Nothing is fetched, so a dependency from git has no folder until the `cache` has it.
    #[must_use]
    pub fn folder(&self, root: &Path, cache: &GitCache) -> Option<PathBuf> {
        let folder: PathBuf = match &self.from {
            DependencyFrom::Path(path) => root.join(path),
            DependencyFrom::Git(git) => cache.cached_folder(git)?.join(git.root()),
        };
        Some(normalize_path(folder.as_path()))
    }
}

/// Serializes the `mount` as its name.
fn serialize_mount<S>(mount: &ModName, serializer: S) -> Result<S::Ok, S::Error>
where
    S: Serializer,
{
    serializer.serialize_str(mount.value())
}

/// Deserializes a mount, which must be a mod name.
fn deserialize_mount<'de, D>(deserializer: D) -> Result<ModName, D::Error>
where
    D: Deserializer<'de>,
{
    ModName::new(String::deserialize(deserializer)?).map_err(D::Error::custom)
}
