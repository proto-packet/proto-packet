use crate::{CliError, Command};
use clerr::Report;
use proto_packet_compile::CompileError;
use proto_packet_parse::{ParseError, SchemaFormatter};
use std::collections::BTreeSet;
use std::fs::{OpenOptions, Permissions};
use std::io::{Error, ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

/// Monotonic counter for unique atomic formatting temporary files.
static NEXT_TEMP_ID: AtomicU64 = AtomicU64::new(0);

impl Command {
    //! Format

    /// Formats the schema files of the `paths` in place, or checks them if `check` is set.
    ///
    /// # Note
    /// - A path is a schema file, or a folder whose schema files are formatted.
    /// - A file that is already formatted isn't written.
    /// - Every file is formatted, and then the errors of all of them are reported.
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

    /// Gets the deduplicated schema files of the `paths` and their sub-folders.
    fn schema_files(&self, paths: &[PathBuf]) -> Result<Vec<PathBuf>, Vec<Report>> {
        let mut files: Vec<PathBuf> = Vec::default();
        let mut seen: BTreeSet<PathBuf> = BTreeSet::default();
        let mut push_unique = |path: PathBuf| {
            let key: PathBuf = std::fs::canonicalize(&path).unwrap_or_else(|_| path.clone());
            if seen.insert(key) {
                files.push(path);
            }
        };
        for path in paths {
            if path.is_dir() {
                let found: Vec<PathBuf> = self
                    .compiler(None)?
                    .project_reader()
                    .schema_file_paths(path.as_path())
                    .map_err(|error: CompileError| error.reports())?;
                for file in found {
                    push_unique(file);
                }
            } else {
                push_unique(path.clone());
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
            write_atomic(file, formatted.as_bytes()).map_err(|error: Error| {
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

/// Writes `content` to a sibling temp file and atomically renames it over `target`.
fn write_atomic(target: &Path, content: &[u8]) -> Result<(), Error> {
    let parent: &Path = target.parent().unwrap_or_else(|| Path::new("."));
    let stem: String = target
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| "schema".to_string());
    let pid: u32 = std::process::id();
    let permissions: Option<Permissions> = std::fs::metadata(target)
        .ok()
        .map(|meta| meta.permissions());
    let (tmp_path, mut tmp_file) = loop {
        let seq: u64 = NEXT_TEMP_ID.fetch_add(1, Ordering::Relaxed);
        let candidate: PathBuf = parent.join(format!(".{stem}.packet-fmt-{pid}-{seq}.tmp"));
        match OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&candidate)
        {
            Ok(file) => break (candidate, file),
            Err(error) if error.kind() == ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(error),
        }
    };
    let result: Result<(), Error> = (|| {
        if let Some(perms) = permissions {
            let _ = tmp_file.set_permissions(perms);
        }
        tmp_file.write_all(content)?;
        tmp_file.sync_all()?;
        drop(tmp_file);
        std::fs::rename(&tmp_path, target)
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(&tmp_path);
    }
    result
}
