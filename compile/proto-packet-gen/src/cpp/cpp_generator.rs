use crate::{ConfigChecker, GenError, GeneratedFileQueue, Generator, Language};
use proto_packet_tree::{LinkedProject, ModPathRef, SchemaFile};
use std::path::PathBuf;

/// A generator of C++ code.
///
/// # Note
/// - The code is C++20, & it uses the header-only runtime in `dep/dep-cpp`.
#[must_use]
#[derive(Clone, Debug, Default)]
pub struct CppGenerator {
    package: Option<String>,
}

impl CppGenerator {
    //! Constants

    /// The language of the generator.
    pub(crate) const LANGUAGE: Language = Language::Cpp;
}

impl CppGenerator {
    //! Package

    /// Gets the root namespace of the generated code. (ex: `app::model`)
    pub fn package(&self) -> Option<&str> {
        self.package.as_deref()
    }

    /// Sets the `package`. Returns the generator itself. (see [Self::package])
    pub fn with_package(mut self, package: Option<String>) -> Self {
        self.package = package;
        self
    }

    /// Checks if the `package` is a namespace the generated code can be in. (ex: `app::model`)
    ///
    /// # Note
    /// - Each name is an identifier that starts with a letter & has no `__`, which C++ reserves.
    /// - A name the generated code escapes is reserved too. (ex: `std` or `class`)
    #[must_use]
    pub fn is_namespace(package: &str) -> bool {
        package.split("::").all(|name: &str| {
            name.starts_with(|c: char| c.is_ascii_alphabetic())
                && name
                    .chars()
                    .all(|c: char| c.is_ascii_alphanumeric() || c == '_')
                && !name.contains("__")
                && !Self::is_reserved(name)
        })
    }
}

impl Generator for CppGenerator {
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
        self.gen_type_files(project, queue);
        Ok(())
    }

    fn type_paths(&self, mod_path: ModPathRef<'_>, schema_file: &SchemaFile) -> Vec<PathBuf> {
        self.type_dec_paths(mod_path, schema_file)
    }
}
