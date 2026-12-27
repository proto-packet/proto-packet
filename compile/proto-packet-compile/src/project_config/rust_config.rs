use proto_packet_gen::rust::RustGenerator;
use serde::de::Error;
use serde::{Deserialize, Deserializer, Serialize};

/// The config of the generated Rust code of a project.
#[must_use]
#[derive(Clone, Eq, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct RustConfig {
    serde: bool,
    #[serde(
        skip_serializing_if = "Option::is_none",
        deserialize_with = "deserialize_feature"
    )]
    serde_feature: Option<String>,
    writers: bool,
}

impl Default for RustConfig {
    fn default() -> Self {
        Self {
            serde: false,
            serde_feature: None,
            writers: true,
        }
    }
}

impl RustConfig {
    //! Generator

    /// Creates the generator of the code.
    pub fn generator(&self) -> RustGenerator {
        RustGenerator::default()
            .with_serde(self.serde)
            .with_serde_feature(self.serde_feature.clone())
            .with_writers(self.writers)
    }
}

/// Deserializes the name of a Cargo feature.
fn deserialize_feature<'de, D>(deserializer: D) -> Result<Option<String>, D::Error>
where
    D: Deserializer<'de>,
{
    let feature: String = String::deserialize(deserializer)?;
    if RustGenerator::is_feature(feature.as_str()) {
        Ok(Some(feature))
    } else {
        Err(D::Error::custom(format!(
            "`{feature}` isn't a valid Cargo feature name"
        )))
    }
}
