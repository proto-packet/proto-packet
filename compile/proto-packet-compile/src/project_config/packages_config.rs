use proto_packet_gen::Language;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// The package of the generated code of a project in each language that has one.
///
/// # Note
/// - A language has the name of its config mod. (ex: `java: com.example.cards`)
/// - The code of a project that depends on it finds its types in the package.
#[must_use]
#[derive(Clone, Eq, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(
    try_from = "BTreeMap<String, String>",
    into = "BTreeMap<String, String>"
)]
pub struct PackagesConfig {
    packages: BTreeMap<String, String>,
}

impl TryFrom<BTreeMap<String, String>> for PackagesConfig {
    type Error = String;

    fn try_from(packages: BTreeMap<String, String>) -> Result<Self, Self::Error> {
        for (name, package) in &packages {
            let language: Language = Self::language(name.as_str())?;
            language
                .check_package(package.as_str())
                .map_err(|rule: &str| {
                    format!("`{package}` can't be the {language} package, since {rule}")
                })?;
        }
        Ok(Self { packages })
    }
}

impl From<PackagesConfig> for BTreeMap<String, String> {
    fn from(config: PackagesConfig) -> Self {
        config.packages
    }
}

impl PackagesConfig {
    //! Languages

    /// Gets the language with the config mod `name`, which must have packages.
    fn language(name: &str) -> Result<Language, String> {
        Language::from_config_mod(name)
            .filter(|language: &Language| language.has_package())
            .ok_or_else(|| {
                let names: Vec<&str> = Language::ALL
                    .iter()
                    .filter(|language: &&Language| language.has_package())
                    .map(|language: &Language| language.config_mod())
                    .collect();
                format!(
                    "`{name}` isn't a language with packages, expected one of: {}",
                    names.join(", ")
                )
            })
    }
}

impl PackagesConfig {
    //! Properties

    /// Gets the package in the `language`.
    #[must_use]
    pub fn package(&self, language: Language) -> Option<&str> {
        self.packages.get(language.config_mod()).map(String::as_str)
    }
}
