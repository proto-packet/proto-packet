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
    /// - A renamed field or case is reported unless renames are ignored.
    pub(crate) fn breaking(
        &self,
        old: &Path,
        new: &Path,
        ignore_renames: bool,
    ) -> Result<(), Vec<Report>> {
        let changes: Vec<FileChanges> = self
            .compiler(None)?
            .breaking_changes(old, new, &self.checker(ignore_renames))
            .map_err(|error: CompileError| error.reports())?;
        self.report_changes(changes.as_slice())
    }

    /// Creates the checker of breaking changes, which ignores renames if `ignore_renames` is set.
    pub(crate) fn checker(&self, ignore_renames: bool) -> BreakingChecker {
        BreakingChecker::default().with_renames_breaking(!ignore_renames)
    }

    /// Fails with the report of each of the `changes`, if there are any.
    pub(crate) fn report_changes(&self, changes: &[FileChanges]) -> Result<(), Vec<Report>> {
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
