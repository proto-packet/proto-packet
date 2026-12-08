use crate::{CliError, Command};
use clerr::Report;
use proto_packet_compile::CompileError;
use proto_packet_parse::{ParseError, SchemaFormatter};
use std::io::Error;
use std::path::{Path, PathBuf};

impl Command {
    //! Format

    /// Formats the schema files of the `paths` in place, or checks them if `check` is set.
    ///
    /// # Note
    /// - A path is a schema file, or a folder whose schema files are formatted.
    /// - A file that is already formatted isn't written.
    /// - Every file is formatted, & then the errors of all of them are reported.
    pub(crate) fn format(&self, paths: &[PathBuf], check: bool) -> Result<(), Vec<Report>> {
        let mut reports: Vec<Report> = Vec::default();
        for file in self.schema_files(paths)? {
            if let Err(file_reports) = self.format_file(file.as_path(), check) {
                reports.extend(file_reports);
            }
        }
        if reports.is_empty() {
            Ok(())
        } else {
            Err(reports)
        }
    }

    /// Gets the schema files of the `paths`, with the ones in each folder & its sub-folders.
    fn schema_files(&self, paths: &[PathBuf]) -> Result<Vec<PathBuf>, Vec<Report>> {
        let mut files: Vec<PathBuf> = Vec::default();
        for path in paths {
            if path.is_dir() {
                let found: Vec<PathBuf> = self
                    .compiler()?
                    .project_reader()
                    .schema_file_paths(path.as_path())
                    .map_err(|error: CompileError| error.reports())?;
                files.extend(found);
            } else {
                files.push(path.clone());
            }
        }
        Ok(files)
    }

    /// Formats the schema `file` in place, or checks that it is formatted if `check` is set.
    fn format_file(&self, file: &Path, check: bool) -> Result<(), Vec<Report>> {
        let source: String = self.read(file)?;
        let formatted: String = SchemaFormatter
            .format(source.as_str())
            .map_err(|errors: Vec<ParseError>| self.parse_reports(file, &source, &errors))?;
        if formatted == source {
            Ok(())
        } else if check {
            Err(vec![
                CliError::NotFormatted {
                    path: file.to_path_buf(),
                }
                .report(),
            ])
        } else {
            std::fs::write(file, formatted).map_err(|error: Error| {
                vec![
                    CliError::WriteSchemaFile {
                        path: file.to_path_buf(),
                        error,
                    }
                    .report(),
                ]
            })
        }
    }

    /// Gets the reports of the parse `errors` of the `source` of the schema `file`.
    fn parse_reports(&self, file: &Path, source: &str, errors: &[ParseError]) -> Vec<Report> {
        let file_name: String = file.display().to_string();
        errors
            .iter()
            .map(|error: &ParseError| error.report(file_name.as_str(), source))
            .collect()
    }
}
