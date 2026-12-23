use crate::Finding;
use clerr::{Code, Properties, Report, Severity};
use lex::lexer::Span;
use proto_packet_breaking::BreakingChange;
use proto_packet_link::LinkWarning;
use proto_packet_parse::SpanReport;
use std::path::{Path, PathBuf};

/// The warnings of a schema file.
pub type FileWarnings = FileFindings<LinkWarning>;

/// The breaking changes of a schema file.
pub type FileChanges = FileFindings<BreakingChange>;

/// The findings of a schema file.
#[must_use]
#[derive(Clone, Eq, PartialEq, Debug)]
pub struct FileFindings<F> {
    path: PathBuf,
    source: String,
    findings: Vec<F>,
}

impl<F> FileFindings<F> {
    //! Construction

    /// Creates the findings of the schema file at the `path` with the `source`.
    ///
    /// # Note
    /// - The `source` is empty if the file can't be read again, and its findings have no spans.
    pub const fn new(path: PathBuf, source: String, findings: Vec<F>) -> Self {
        Self {
            path,
            source,
            findings,
        }
    }
}

impl<F> FileFindings<F> {
    //! Properties

    /// Gets the path of the schema file.
    pub fn path(&self) -> &Path {
        self.path.as_path()
    }

    /// Gets the findings.
    pub fn findings(&self) -> &[F] {
        self.findings.as_slice()
    }

    /// Sets the `path` of the schema file the findings are reported at. (ex: `master:a.pps`)
    pub fn set_path(&mut self, path: PathBuf) {
        self.path = path;
    }
}

impl<F> FileFindings<F>
where
    F: Finding,
{
    //! Reports

    /// Creates the report of each finding, with the `severity`.
    ///
    /// # Note
    /// - A warning that is denied is reported as an error.
    /// - The reports are in the order of the findings in the schema file.
    pub fn reports(&self, severity: Severity) -> Vec<Report> {
        let mut spans: Vec<(Option<Span>, &F)> = self
            .findings
            .iter()
            .map(|finding: &F| (finding.span_in(&self.source), finding))
            .collect();
        spans.sort_by_key(|(span, _): &(Option<Span>, &F)| span.map(Span::offset));
        spans
            .into_iter()
            .map(|(span, finding): (Option<Span>, &F)| self.report(severity, span, finding))
            .collect()
    }

    /// Creates the report of the `finding` at the `span`, with the `severity`.
    ///
    /// # Note
    /// - Without a span the report has the path. (ex: the file changed after it was read)
    fn report(&self, severity: Severity, span: Option<Span>, finding: &F) -> Report {
        let file_name: String = self.path.display().to_string();
        let code: Code = Code::new(severity, finding.code(), finding.to_string());
        let report: Report = Report::from(code);
        match span {
            Some(span) => {
                report.with_entry(span.to_token_info(severity, "", &file_name, &self.source))
            }
            None => report.with_entry(Properties::default().with_property("path", file_name)),
        }
    }
}
