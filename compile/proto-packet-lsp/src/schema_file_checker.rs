use crate::LineIndex;
use lex::lexer::Span;
use lsp_types::{
    Diagnostic, DiagnosticRelatedInformation, DiagnosticSeverity, Location, NumberOrString, Uri,
};
use proto_packet_compile::CompileError;
use proto_packet_gen::Generator;
use proto_packet_gen::rust::RustGenerator;
use proto_packet_parse::{ParseError, SchemaFileTree};
use proto_packet_tree::SchemaFile;
use proto_packet_validate::{SchemaFileValidator, ValidateError};

/// A checker of a schema file, which gives its errors as diagnostics.
#[derive(Clone, Debug)]
pub(crate) struct SchemaFileChecker<'a> {
    uri: &'a Uri,
    source: &'a str,
    lines: LineIndex<'a>,
}

impl SchemaFileChecker<'_> {
    //! Constants

    /// The source of the diagnostics, which an editor shows beside each one.
    const SOURCE: &'static str = "packet";
}

impl<'a> SchemaFileChecker<'a> {
    //! Construction

    /// Creates a new [SchemaFileChecker] of the schema file at the `uri` with the `source`.
    pub(crate) fn new(uri: &'a Uri, source: &'a str) -> Self {
        Self {
            uri,
            source,
            lines: LineIndex::new(source),
        }
    }
}

impl SchemaFileChecker<'_> {
    //! Config

    /// Gets the mods of the config a schema file can have, which are those of the Rust generator.
    pub(crate) fn config_mods() -> Vec<&'static str> {
        vec![RustGenerator::default().config_mod()]
    }
}

impl SchemaFileChecker<'_> {
    //! Check

    /// Checks the schema file alone.
    ///
    /// Returns the validated schema file, or the diagnostics of its errors.
    ///
    /// # Note
    /// - A file that can't be parsed has only its parse errors.
    pub(crate) fn check(&self) -> Result<SchemaFile, Vec<Diagnostic>> {
        let tree: SchemaFileTree =
            SchemaFileTree::parse_source(self.source).map_err(|errors: Vec<ParseError>| {
                errors
                    .iter()
                    .map(|error: &ParseError| self.parse_diagnostic(*error))
                    .collect::<Vec<Diagnostic>>()
            })?;
        SchemaFileValidator::new(self.source, &Self::config_mods())
            .validate(&tree)
            .map_err(|errors: Vec<ValidateError>| {
                errors
                    .iter()
                    .map(|error: &ValidateError| self.validate_diagnostic(error))
                    .collect()
            })
    }

    /// Gets the diagnostics of the `error` of the project, which is an error of the schema file.
    ///
    /// # Note
    /// - A parse or validate error is the errors of the file alone.
    pub(crate) fn project_diagnostics(&self, error: &CompileError) -> Vec<Diagnostic> {
        if matches!(
            error,
            CompileError::Parse { .. } | CompileError::Validate { .. }
        ) {
            return self.check().err().unwrap_or_default();
        }
        let span: Span = error.span_in(self.source).unwrap_or(Span::new(0, 0));
        vec![self.diagnostic(span, error.code(), error.to_string())]
    }

    /// Creates the diagnostic of the parse `error`.
    fn parse_diagnostic(&self, error: ParseError) -> Diagnostic {
        self.diagnostic(
            error.span(),
            error.reason().code(),
            error.message(self.source),
        )
    }

    /// Creates the diagnostic of the validate `error`.
    ///
    /// # Note
    /// - The label of the error is a second line of the message.
    /// - A duplicate also points at the first element.
    fn validate_diagnostic(&self, error: &ValidateError) -> Diagnostic {
        let label: String = error.label();
        let message: String = if label.is_empty() {
            error.to_string()
        } else {
            format!("{error}\n{label}")
        };
        let mut diagnostic: Diagnostic =
            self.diagnostic(error.span(), error.reason().code(), message);
        if let Some(first) = error.first() {
            diagnostic.related_information = Some(vec![DiagnosticRelatedInformation {
                location: Location::new(self.uri.clone(), self.lines.range(first)),
                message: error.first_label().to_string(),
            }]);
        }
        diagnostic
    }

    /// Creates the diagnostic of the error with the `code` & the `message` at the `span`.
    fn diagnostic(&self, span: Span, code: &str, message: String) -> Diagnostic {
        Diagnostic {
            range: self.lines.range(span),
            severity: Some(DiagnosticSeverity::ERROR),
            code: Some(NumberOrString::String(code.to_string())),
            source: Some(Self::SOURCE.to_string()),
            message,
            ..Diagnostic::default()
        }
    }
}
