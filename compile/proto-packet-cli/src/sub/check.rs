use crate::Command;
use clerr::Report;
use proto_packet_compile::{CompileError, FileWarnings};
use std::path::Path;

impl Command {
    //! Check

    /// Checks the project in the `source` folder and prints its warnings, without generating code.
    pub(crate) fn check(&self, source: &Path) -> Result<(), Vec<Report>> {
        let warnings: Vec<FileWarnings> = self
            .compiler(Some(source))?
            .check(source)
            .map_err(|error: CompileError| error.reports())?;
        self.print_warnings(warnings.as_slice());
        Ok(())
    }
}
