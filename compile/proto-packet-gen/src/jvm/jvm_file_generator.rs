use crate::jvm::{JvmContext, JvmGenerator};
use crate::{GenError, GeneratedFile, GeneratedFileQueue};
use proto_packet_tree::{LinkedProject, ModPath, TypeDec};

/// The files a JVM generator makes.
pub(crate) trait JvmFileGenerator: JvmGenerator {
    /// Generates the files of the `type_dec` of the schema file with the `mod_path`.
    fn gen_type_dec_files(
        &self,
        context: &JvmContext,
        mod_path: &ModPath,
        type_dec: &TypeDec,
    ) -> Result<Vec<GeneratedFile>, GenError>;

    /// Generates the files of each type of the `project` onto the `queue`.
    fn gen_files(
        &self,
        project: &LinkedProject,
        queue: &GeneratedFileQueue,
    ) -> Result<(), GenError> {
        let context: JvmContext = JvmContext::new(self, project)?;
        for (mod_path, schema_file) in project.schema_files() {
            for type_dec in schema_file.type_decs() {
                for file in self.gen_type_dec_files(&context, mod_path, type_dec)? {
                    queue.push(file);
                }
            }
        }
        Ok(())
    }
}
