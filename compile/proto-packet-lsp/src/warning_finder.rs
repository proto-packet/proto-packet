use crate::{IndexedFile, LineIndex, ProjectIndex};
use lex::lexer::Span;
use lsp_types::{Diagnostic, DiagnosticSeverity, DiagnosticTag, NumberOrString};
use proto_packet_compile::Finding;
use proto_packet_link::LinkWarning;
use proto_packet_parse::{NameTree, TypeDecTree};
use std::path::Path;

/// A finder of the warnings of the schema files of a project.
///
/// Each other name of a deprecated type has a hint.
#[derive(Copy, Clone, Debug)]
pub(crate) struct WarningFinder<'a> {
    index: &'a ProjectIndex,
}

impl WarningFinder<'_> {
    //! Constants

    /// The source of the diagnostics.
    const SOURCE: &'static str = "packet";
}

impl<'a> WarningFinder<'a> {
    //! Construction

    /// Creates a new [WarningFinder] of the schema files of the project of the `index`.
    pub(crate) const fn new(index: &'a ProjectIndex) -> Self {
        Self { index }
    }
}

impl WarningFinder<'_> {
    //! Find

    /// Finds the diagnostics of the `warnings` of the schema file at the `path`.
    ///
    /// # Note
    /// - The `warnings` are of the last check of the project, and their spans are in the open text.
    /// - An unused import has the unnecessary tag, so an editor fades it.
    /// - A use of a deprecated type has the deprecated tag, so an editor strikes it through.
    /// - Each other name of a deprecated type has a hint with the tag. (ex: in a deprecated type)
    pub(crate) fn find(&self, path: &Path, warnings: &[LinkWarning]) -> Vec<Diagnostic> {
        let Some(file) = self.index.file(path) else {
            return Vec::default();
        };
        let lines: LineIndex<'_> = LineIndex::new(file.source());
        let spans: Vec<(Span, &LinkWarning)> = warnings
            .iter()
            .filter_map(|warning: &LinkWarning| Some((warning.span_in(file.source())?, warning)))
            .collect();
        let mut diagnostics: Vec<Diagnostic> = spans
            .iter()
            .map(|(span, warning): &(Span, &LinkWarning)| {
                self.warning_diagnostic(&lines, *span, warning)
            })
            .collect();
        for (span, message) in self.deprecated_names(file) {
            if !spans
                .iter()
                .any(|(warned, _): &(Span, &LinkWarning)| *warned == span)
            {
                diagnostics.push(self.deprecated_hint(&lines, span, message));
            }
        }
        diagnostics
    }

    /// Creates the diagnostic of the `warning` at the `span`, at its range in the `lines`.
    fn warning_diagnostic(
        &self,
        lines: &LineIndex<'_>,
        span: Span,
        warning: &LinkWarning,
    ) -> Diagnostic {
        let tag: DiagnosticTag = match warning {
            LinkWarning::UnusedImport { .. } => DiagnosticTag::UNNECESSARY,
            LinkWarning::DeprecatedType { .. } => DiagnosticTag::DEPRECATED,
        };
        Diagnostic {
            range: lines.range(span),
            severity: Some(DiagnosticSeverity::WARNING),
            code: Some(NumberOrString::String(warning.code().to_string())),
            source: Some(Self::SOURCE.to_string()),
            message: warning.to_string(),
            tags: Some(vec![tag]),
            ..Diagnostic::default()
        }
    }

    /// Creates the hint with the `message` of a name of a deprecated type at the `span`.
    fn deprecated_hint(&self, lines: &LineIndex<'_>, span: Span, message: String) -> Diagnostic {
        Diagnostic {
            range: lines.range(span),
            severity: Some(DiagnosticSeverity::HINT),
            source: Some(Self::SOURCE.to_string()),
            message,
            tags: Some(vec![DiagnosticTag::DEPRECATED]),
            ..Diagnostic::default()
        }
    }

    /// Finds each name in the `file` that names a deprecated type, with the message that says so.
    fn deprecated_names(&self, file: &IndexedFile) -> Vec<(Span, String)> {
        file.names()
            .into_iter()
            .filter_map(|name: &NameTree| {
                let qualified: String = file.resolve(name)?;
                let (_, type_dec): (&IndexedFile, &TypeDecTree) =
                    self.index.declaration(qualified.as_str())?;
                type_dec.deprecated()?;
                Some((name.span(), format!("the type `{qualified}` is deprecated")))
            })
            .collect()
    }
}
