use crate::link_warning_span;
use clerr::{Code, Properties, Report, Severity};
use lex::lexer::Span;
use proto_packet_link::LinkWarning;
use proto_packet_parse::SpanReport;
use std::path::{Path, PathBuf};

/// The warnings of a schema file.
#[must_use]
#[derive(Clone, Eq, PartialEq, Debug)]
pub struct FileWarnings {
    path: PathBuf,
    source: String,
    warnings: Vec<LinkWarning>,
}

impl FileWarnings {
    //! Construction

    /// Creates the [FileWarnings] of the schema file at the `path` with the `source`.
    ///
    /// # Note
    /// - The `source` is empty if the file can't be read again, & its warnings have no spans.
    pub const fn new(path: PathBuf, source: String, warnings: Vec<LinkWarning>) -> Self {
        Self {
            path,
            source,
            warnings,
        }
    }
}

impl FileWarnings {
    //! Properties

    /// Gets the path of the schema file.
    pub fn path(&self) -> &Path {
        self.path.as_path()
    }

    /// Gets the warnings.
    pub fn warnings(&self) -> &[LinkWarning] {
        self.warnings.as_slice()
    }
}

impl FileWarnings {
    //! Reports

    /// Creates the report of each warning, with the `severity`.
    ///
    /// # Note
    /// - A warning that is denied is reported as an error.
    /// - The reports are in the order of the warnings in the schema file.
    pub fn reports(&self, severity: Severity) -> Vec<Report> {
        let mut spans: Vec<(Option<Span>, &LinkWarning)> = self
            .warnings
            .iter()
            .map(|warning: &LinkWarning| (link_warning_span(&self.source, warning), warning))
            .collect();
        spans.sort_by_key(|(span, _): &(Option<Span>, &LinkWarning)| span.map(Span::offset));
        spans
            .into_iter()
            .map(|(span, warning): (Option<Span>, &LinkWarning)| {
                self.report(severity, span, warning)
            })
            .collect()
    }

    /// Creates the report of the `warning` at the `span`, with the `severity`.
    ///
    /// # Note
    /// - Without a span the report has the path. (ex: the file changed after it was read)
    fn report(&self, severity: Severity, span: Option<Span>, warning: &LinkWarning) -> Report {
        let file_name: String = self.path.display().to_string();
        let report: Report = Report::from(Code::new(severity, warning.code(), warning.to_string()));
        match span {
            Some(span) => {
                report.with_entry(span.to_token_info(severity, "", &file_name, &self.source))
            }
            None => report.with_entry(Properties::default().with_property("path", file_name)),
        }
    }
}
