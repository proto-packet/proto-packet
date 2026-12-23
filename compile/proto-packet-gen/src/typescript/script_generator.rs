use crate::typescript::{Dialect, FileContext};
use crate::{
    ConfigChecker, GenError, GeneratedFileQueue, Language, ProjectLayout, ServiceClients,
    StructDependencies, value_type_decs,
};
use proto_packet_tree::{LinkedProject, ModPathRef, SchemaFile};
use std::path::PathBuf;

/// A generator of script code, shared by the TypeScript and the JavaScript generators.
///
/// # Note
/// - Each schema file is a module, with a type and a codec of the same name for each type.
/// - The codec has the code of the type, and the runtime package `proto-packet` has the rest.
/// - A service is an interface, and a class that dispatches its calls to an implementation.
/// - A service with calls has a client, which makes its calls through a transport.
/// - A client gets the clients of the sub-services of its service.
/// - The JSON types are only a type of the JSON of each type, with none of that.
#[must_use]
#[derive(Clone, Debug)]
pub(crate) struct ScriptGenerator {
    dialect: Dialect,
    package: Option<String>,
    json_types: bool,
}

impl ScriptGenerator {
    //! Construction

    /// Creates a new generator of the code of the `dialect`.
    pub(crate) const fn new(dialect: Dialect) -> Self {
        Self {
            dialect,
            package: None,
            json_types: false,
        }
    }
}

impl ScriptGenerator {
    //! Package

    /// Gets the npm package name of the target folder. (ex: `@example/model`)
    pub(crate) fn package(&self) -> Option<&str> {
        self.package.as_deref()
    }

    /// Sets the `package`. Returns the generator itself. (see [Self::package])
    pub(crate) fn with_package(mut self, package: Option<String>) -> Self {
        self.package = package;
        self
    }

    /// Checks if the `package` is a valid npm package name or subpath. (ex: `@example/cards`)
    #[must_use]
    pub(crate) fn is_package(package: &str) -> bool {
        if package.is_empty() {
            return false;
        }
        let mut segments = package.split('/');
        let first: &str = segments.next().unwrap_or_default();
        let is_pkg_part = |part: &str| -> bool {
            !part.is_empty()
                && !part.starts_with('.')
                && !part.starts_with('_')
                && part
                    .bytes()
                    .all(|b: u8| matches!(b, b'a'..=b'z' | b'0'..=b'9' | b'.' | b'_' | b'~' | b'-'))
        };
        let is_subpath_part = |part: &str| -> bool {
            !part.is_empty()
                && part != "."
                && part != ".."
                && part.bytes().all(|b: u8| {
                    matches!(
                        b,
                        b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'.' | b'_' | b'~' | b'-'
                    )
                })
        };
        if let Some(scope) = first.strip_prefix('@') {
            let Some(name) = segments.next() else {
                return false;
            };
            if !is_pkg_part(scope) || !is_pkg_part(name) {
                return false;
            }
        } else if !is_pkg_part(first) {
            return false;
        }
        segments.all(is_subpath_part)
    }
}

impl ScriptGenerator {
    //! JSON Types

    /// Checks if only the types of the JSON are generated, with no code.
    #[must_use]
    pub(crate) const fn is_json_types(&self) -> bool {
        self.json_types
    }

    /// Sets if only the types of the JSON are generated. Returns the generator itself.
    ///
    /// # Note
    /// - The dialect must have its types in its code files.
    pub(crate) const fn with_json_types(mut self, json_types: bool) -> Self {
        debug_assert!(!json_types || self.dialect.is_typed());

        self.json_types = json_types;
        self
    }
}

impl ScriptGenerator {
    //! Properties

    /// Gets the dialect.
    pub(crate) const fn dialect(&self) -> Dialect {
        self.dialect
    }

    /// Gets the language.
    pub(crate) const fn language(&self) -> Language {
        self.dialect.language()
    }
}

impl ScriptGenerator {
    //! Generate

    /// Checks that the code of the `project` can be generated, without generating it.
    pub(crate) fn check(&self, project: &LinkedProject) -> Result<(), GenError> {
        ConfigChecker::new(self.language()).check(project)?;
        self.check_names(project)
    }

    /// Generates the files of the `project` into the `queue`.
    ///
    /// # Note
    /// - A schema file with no types has no files.
    pub(crate) fn generate(
        &self,
        project: &LinkedProject,
        queue: &GeneratedFileQueue,
    ) -> Result<(), GenError> {
        self.check(project)?;
        let layout: ProjectLayout = ProjectLayout::new(project);
        let dependencies: StructDependencies = StructDependencies::new(project);
        let clients: ServiceClients = ServiceClients::new(project);
        for (mod_path, schema_file) in project.schema_files() {
            if self.has_types(schema_file) {
                let context: FileContext<'_> = FileContext::new(
                    self,
                    project,
                    &layout,
                    &dependencies,
                    &clients,
                    mod_path.to_ref(),
                    schema_file,
                );
                for file in context.gen_files() {
                    queue.push(file);
                }
            }
        }
        Ok(())
    }

    /// Gets the paths of the files written for the types of the `schema_file` with the `mod_path`.
    pub(crate) fn type_paths(
        &self,
        mod_path: ModPathRef<'_>,
        schema_file: &SchemaFile,
    ) -> Vec<PathBuf> {
        if self.has_types(schema_file) {
            self.file_paths(mod_path)
        } else {
            Vec::default()
        }
    }

    /// Checks if the `schema_file` has a type, which each has code.
    ///
    /// # Note
    /// - A service has no JSON type, so a schema file with only services has none.
    fn has_types(&self, schema_file: &SchemaFile) -> bool {
        if self.json_types {
            value_type_decs(schema_file).next().is_some()
        } else {
            !schema_file.type_decs().is_empty()
        }
    }
}
