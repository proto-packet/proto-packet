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

/// The place of the schema files of a dependency.
#[must_use]
#[derive(Clone, Eq, PartialEq, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct DependencyFrom {
    path: PathBuf,
}

impl DependencyConfig {
    //! Properties

    /// Gets the mod the dependency is mounted on.
    pub const fn mount(&self) -> &ModName {
        &self.mount
    }

    /// Gets the path of the root folder of the dependency, from the folder of the config file.
    pub fn path(&self) -> &Path {
        self.from.path.as_path()
    }

    /// Sets the `path` of the root folder of the dependency. Returns the config itself.
    pub fn with_path(mut self, path: PathBuf) -> Self {
        self.from.path = path;
        self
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
