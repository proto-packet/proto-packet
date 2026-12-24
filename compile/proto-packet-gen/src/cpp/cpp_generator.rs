use crate::{ConfigChecker, GenError, GeneratedFileQueue, Generator, Language};
use proto_packet_tree::{LinkedProject, ModPathRef, SchemaFile};
use std::path::PathBuf;

/// A generator of C++ code.
///
/// # Note
/// - The code is C++20, and it uses the header-only runtime in `dep/dep-cpp`.
#[must_use]
#[derive(Clone, Debug, Default)]
pub struct CppGenerator {
    package: Option<String>,
    coroutines: bool,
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
    /// - Each name is an identifier that starts with a letter and has no `__`, which C++ reserves.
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

impl CppGenerator {
    //! Coroutines

    /// Checks if the calls of the services and the clients are coroutines.
    ///
    /// # Note
    /// - The code of a service then includes `proto_packet/async_service.hpp`.
    #[must_use]
    pub const fn is_coroutines(&self) -> bool {
        self.coroutines
    }

    /// Sets if the calls are `coroutines`. Returns the generator itself. (see
    /// [Self::is_coroutines])
    pub const fn with_coroutines(mut self, coroutines: bool) -> Self {
        self.coroutines = coroutines;
        self
    }

    /// Gets the C++ type that a function returns for a `result`.
    ///
    /// # Note
    /// - It is a task of the `result` when the calls are coroutines.
    pub(crate) fn returned(&self, result: &str) -> String {
        if self.coroutines {
            format!("proto_packet::Task<{result}>")
        } else {
            result.to_string()
        }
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
        self.gen_type_files(project, queue)
    }

    fn type_paths(&self, mod_path: ModPathRef<'_>, schema_file: &SchemaFile) -> Vec<PathBuf> {
        self.type_dec_paths(mod_path, schema_file)
    }
}
