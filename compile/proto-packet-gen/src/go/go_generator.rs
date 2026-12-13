use crate::go::{GoContext, GoFile, GoNames};
use crate::{ConfigChecker, GenError, GeneratedFile, GeneratedFileQueue, Generator, Language};
use proto_packet_tree::{LinkedProject, ModPathRef, SchemaFile};
use std::path::PathBuf;

/// A generator of Go code.
///
/// # Note
/// - Each schema file is a package, in a folder of its mod path, with one file.
#[must_use]
#[derive(Clone, Debug, Default)]
pub struct GoGenerator {
    package: Option<String>,
}

impl GoGenerator {
    //! Constants

    /// The language of the generator.
    pub(crate) const LANGUAGE: Language = Language::Go;
}

impl GoGenerator {
    //! Package

    /// Gets the import path of the target folder. (ex: `example.com/app/model`)
    pub fn package(&self) -> Option<&str> {
        self.package.as_deref()
    }

    /// Sets the `package`. Returns the generator itself. (see [Self::package])
    pub fn with_package(mut self, package: Option<String>) -> Self {
        self.package = package;
        self
    }

    /// Checks if the `package` is a safe Go import path.
    #[must_use]
    pub fn is_import_path(package: &str) -> bool {
        !package.is_empty()
            && package.split('/').all(|segment: &str| {
                !segment.is_empty()
                    && !segment.starts_with('.')
                    && segment.bytes().all(|byte: u8| {
                        byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_' | b'~')
                    })
            })
    }
}

impl GoGenerator {
    //! Paths

    /// Gets the path of the file of the schema file with the `mod_path`, in the target folder.
    fn file_path(&self, mod_path: ModPathRef<'_>) -> PathBuf {
        let mut path: PathBuf = GoNames.package_folders(mod_path).iter().collect();
        path.push(GoNames.file_name(mod_path));
        path
    }
}

impl Generator for GoGenerator {
    fn language(&self) -> Language {
        Self::LANGUAGE
    }

    fn check(&self, project: &LinkedProject) -> Result<(), GenError> {
        ConfigChecker::new(Self::LANGUAGE).check(project)?;
        self.check_names(project)?;
        self.check_imports(project)
    }

    fn generate(
        &self,
        project: &LinkedProject,
        queue: &GeneratedFileQueue,
    ) -> Result<(), GenError> {
        self.check(project)?;
        let context: GoContext<'_> = GoContext::new(project, self.package().unwrap_or_default());
        for (mod_path, schema_file) in project.schema_files() {
            let file: GoFile<'_> = GoFile::new(&context, mod_path, schema_file);
            let code: String = file.gen_file(schema_file);
            queue.push(GeneratedFile::new(self.file_path(mod_path.to_ref()), code));
        }
        Ok(())
    }

    fn type_paths(&self, mod_path: ModPathRef<'_>, _schema_file: &SchemaFile) -> Vec<PathBuf> {
        vec![self.file_path(mod_path)]
    }
}
