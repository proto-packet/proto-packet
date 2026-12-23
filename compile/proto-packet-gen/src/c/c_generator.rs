use crate::c::CContext;
use crate::{ConfigChecker, GenError, GeneratedFile, GeneratedFileQueue, Generator, Language};
use proto_packet_tree::{LinkedProject, ModPathRef, SchemaFile};
use std::path::PathBuf;

/// A generator of C code.
///
/// # Note
/// - The code is a header and a source file for the whole project, since C has no modules.
/// - A type is a C struct, and a `pp_type` that tells the runtime how to encode it.
/// - The runtime encodes, decodes, compares and writes JSON for every type with one codec.
/// - A service is a C struct of a function for each call, and a `pp_service_info` of its calls.
#[must_use]
#[derive(Clone, Debug, Default)]
pub struct CGenerator {
    package: Option<String>,
}

impl CGenerator {
    //! Constants

    /// The language of the generator.
    pub(crate) const LANGUAGE: Language = Language::C;

    /// The name of the files without a package.
    const FILE_NAME: &'static str = "packet";
}

impl CGenerator {
    //! Package

    /// Gets the prefix of the names of the generated code. (ex: `app`)
    pub fn package(&self) -> Option<&str> {
        self.package.as_deref()
    }

    /// Sets the `package`. Returns the generator itself. (see [Self::package])
    pub fn with_package(mut self, package: Option<String>) -> Self {
        self.package = package;
        self
    }

    /// Checks if the `package` is a valid C identifier prefix and file stem.
    #[must_use]
    pub fn is_package(package: &str) -> bool {
        package.starts_with(|c: char| c.is_ascii_alphabetic())
            && package
                .chars()
                .all(|c: char| c.is_ascii_alphanumeric() || c == '_')
            && !package.contains("__")
    }

    /// Gets the prefix of every global name, which is empty without a package.
    fn prefix(&self) -> String {
        self.package
            .as_deref()
            .map(|package: &str| format!("{package}_"))
            .unwrap_or_default()
    }
}

impl CGenerator {
    //! Files

    /// Gets the name of the header file. (ex: `app.h`)
    pub(crate) fn header_file_name(&self) -> String {
        format!("{}.h", self.package().unwrap_or(Self::FILE_NAME))
    }

    /// Gets the path of the header file.
    pub(crate) fn header_path(&self) -> PathBuf {
        PathBuf::from(self.header_file_name())
    }

    /// Gets the path of the source file. (ex: `app.c`)
    pub(crate) fn source_path(&self) -> PathBuf {
        PathBuf::from(format!("{}.c", self.package().unwrap_or(Self::FILE_NAME)))
    }

    /// Creates the generated file at the `path` with the `code`.
    ///
    /// # Note
    /// - The code is under the line that marks the file as generated, and the runtime it needs.
    pub(crate) fn generated_file(&self, path: PathBuf, code: String) -> GeneratedFile {
        let marker: String = GeneratedFile::marker_line("//");
        let version: &str = env!("CARGO_PKG_VERSION");
        let runtime: String = format!("// It needs the runtime of the same version: {version}");
        let content: String = format!("{marker}\n{runtime}\n\n{code}");
        GeneratedFile::new(path, content)
    }
}

impl CGenerator {
    //! Context

    /// Creates the context of the linked `project`.
    ///
    /// # Errors
    /// Returns an error if two names of the generated code are the same.
    fn context<'a>(&self, project: &'a LinkedProject) -> Result<CContext<'a>, GenError> {
        let context: CContext<'a> = CContext::new(self.prefix(), project)?;
        context.check_names()?;
        Ok(context)
    }
}

impl Generator for CGenerator {
    fn language(&self) -> Language {
        Self::LANGUAGE
    }

    fn check(&self, project: &LinkedProject) -> Result<(), GenError> {
        ConfigChecker::new(Self::LANGUAGE).check(project)?;
        self.context(project).map(|_| ())
    }

    fn generate(
        &self,
        project: &LinkedProject,
        queue: &GeneratedFileQueue,
    ) -> Result<(), GenError> {
        ConfigChecker::new(Self::LANGUAGE).check(project)?;
        let context: CContext<'_> = self.context(project)?;
        queue.push(self.gen_header(&context));
        queue.push(self.gen_source(&context));
        Ok(())
    }

    fn type_paths(&self, _mod_path: ModPathRef<'_>, _schema_file: &SchemaFile) -> Vec<PathBuf> {
        vec![self.header_path(), self.source_path()]
    }
}
