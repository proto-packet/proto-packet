use crate::{GenError, GeneratedFileQueue, Generator, Language};
use proto_packet_tree::{LinkedProject, Project, QualifiedName, WithTypeName};
use std::collections::BTreeMap;

/// A generator of Rust code.
#[must_use]
#[derive(Clone, Debug, Default)]
pub struct RustGenerator {
    serde: bool,
    type_names: BTreeMap<String, String>,
}

impl RustGenerator {
    //! Constants

    /// The language of the generator.
    pub(crate) const LANGUAGE: Language = Language::Rust;

    /// The mod of the config names of the generator.
    pub(crate) const CONFIG_MOD: &'static str = "rust";
}

impl RustGenerator {
    //! Serde

    /// Checks if the generated types implement serde.
    ///
    /// # Note
    /// - The generated code then needs the `serde` feature of the runtime.
    #[must_use]
    pub const fn is_serde(&self) -> bool {
        self.serde
    }

    /// Sets if the generated types implement serde.
    pub const fn set_serde(&mut self, serde: bool) {
        self.serde = serde;
    }

    /// Sets if the generated types implement serde. Returns the generator itself.
    pub const fn with_serde(mut self, serde: bool) -> Self {
        self.serde = serde;
        self
    }
}

impl RustGenerator {
    //! Project

    /// Creates the generator of the linked `project`.
    ///
    /// # Note
    /// - The generator knows the names in Rust of the renamed types of the project.
    fn for_project(&self, project: &Project) -> Self {
        let mut type_names: BTreeMap<String, String> = BTreeMap::default();
        for (mod_path, schema_file) in project.schema_files() {
            for type_dec in schema_file.type_decs() {
                let rust_name: &str = self.type_dec_rust_name(type_dec);
                if rust_name != type_dec.type_name().value() {
                    let name: QualifiedName =
                        QualifiedName::from_parts(mod_path.to_ref(), type_dec.type_name());
                    type_names.insert(name.to_string(), rust_name.to_string());
                }
            }
        }
        Self {
            serde: self.serde,
            type_names,
        }
    }

    /// Gets the name in Rust of the renamed type with the linked `name`.
    pub(crate) fn renamed_type(&self, name: &str) -> Option<&str> {
        self.type_names.get(name).map(String::as_str)
    }
}

impl Generator for RustGenerator {
    fn config_mod(&self) -> &'static str {
        Self::CONFIG_MOD
    }

    fn check(&self, project: &LinkedProject) -> Result<(), GenError> {
        self.check_config(project)?;
        self.check_names(project)
    }

    fn generate(
        &self,
        project: &LinkedProject,
        queue: &GeneratedFileQueue,
    ) -> Result<(), GenError> {
        self.check(project)?;
        let generator: Self = self.for_project(project);
        std::thread::scope(|scope| {
            scope.spawn(|| generator.gen_mod_files(project, queue));
            scope.spawn(|| generator.gen_type_dec_files(project, queue));
        });
        Ok(())
    }
}
