use crate::{GenError, GeneratedFileQueue};
use proto_packet_tree::LinkedProject;

/// A generator of the code of one language.
pub trait Generator: Send + Sync {
    /// Checks that the code of the `project` can be generated, without generating it.
    fn check(&self, project: &LinkedProject) -> Result<(), GenError>;

    /// Generates the files of the `project` into the `queue`.
    ///
    /// # Note
    /// - A project whose names conflict in the generated code fails before generating any file.
    fn generate(&self, project: &LinkedProject, queue: &GeneratedFileQueue)
    -> Result<(), GenError>;
}
