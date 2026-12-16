use crate::Command;
use clerr::Report;
use proto_packet_compile::{CompileError, FileWarnings};
use std::path::Path;

impl Command {
    //! Compile

    /// Compiles the project in the `source` folder to Rust code in the `target` folder.
    pub(crate) fn compile(&self, source: &Path, target: &Path) -> Result<(), Vec<Report>> {
        let warnings: Vec<FileWarnings> = self
            .compiler(Some(source))?
            .compile(source, target)
            .map_err(|error: CompileError| error.reports())?;
        self.print_warnings(warnings.as_slice());
        Ok(())
    }
}
