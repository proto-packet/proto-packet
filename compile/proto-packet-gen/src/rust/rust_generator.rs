use crate::{ConfigChecker, GenError, GeneratedFileQueue, Generator, Language};
use proto_packet_tree::{LinkedProject, ModPathRef, SchemaFile, TypeDec};
use std::path::PathBuf;
use std::thread::Scope;

/// A generator of Rust code.
#[must_use]
#[derive(Clone, Debug, Default)]
pub struct RustGenerator {
    serde: bool,
}

impl RustGenerator {
    //! Constants

    /// The language of the generator.
    pub(crate) const LANGUAGE: Language = Language::Rust;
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

impl Generator for RustGenerator {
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
        std::thread::scope(|scope: &Scope<'_, '_>| {
            scope.spawn(|| self.gen_mod_files(project, queue));
            scope.spawn(|| self.gen_type_dec_files(project, queue));
        });
        Ok(())
    }

    fn type_paths(&self, mod_path: ModPathRef<'_>, schema_file: &SchemaFile) -> Vec<PathBuf> {
        let mod_folder: PathBuf = self.mod_folder(mod_path);
        schema_file
            .type_decs()
            .iter()
            .map(|type_dec: &TypeDec| self.type_dec_path(mod_folder.as_path(), type_dec))
            .collect()
    }
}
