use crate::Command;
use clerr::{Report, Severity};
use proto_packet_breaking::BreakingChecker;
use proto_packet_compile::{CompileError, FileChanges};
use std::path::Path;

impl Command {
    //! Breaking

    /// Checks the project in the `new` folder for changes that break the data of the `old` one.
    ///
    /// # Note
    /// - Each breaking change is reported as an error.
    pub(crate) fn breaking(&self, old: &Path, new: &Path) -> Result<(), Vec<Report>> {
        let changes: Vec<FileChanges> = self
            .compiler()
            .breaking_changes(old, new, &BreakingChecker::default())
            .map_err(|error: CompileError| error.reports())?;
        let reports: Vec<Report> = changes
            .iter()
            .flat_map(|file: &FileChanges| file.reports(Severity::Error))
            .collect();
        if reports.is_empty() {
            Ok(())
        } else {
            Err(reports)
        }
    }
}
