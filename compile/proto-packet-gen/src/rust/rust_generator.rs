use crate::{GenError, GeneratedFileQueue, Generator, Language};
use proto_packet_tree::LinkedProject;

/// A generator of Rust code.
#[must_use]
#[non_exhaustive]
#[derive(Clone, Debug, Default)]
pub struct RustGenerator;

impl RustGenerator {
    //! Constants

    /// The language of the generator.
    pub(crate) const LANGUAGE: Language = Language::Rust;
}

impl Generator for RustGenerator {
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
        self.gen_mod_files(project, queue);
        Ok(())
    }
}
