use crate::ValidateErrorReason;
use clerr::{Report, Severity};
use lex::lexer::Span;
use proto_packet_parse::SpanReport;
use proto_packet_tree::TreeError;
use std::fmt::{Display, Formatter};

/// An error validating a schema file.
#[must_use]
#[derive(Clone, Eq, PartialEq, Hash, Debug)]
pub struct ValidateError {
    span: Span,
    reason: ValidateErrorReason,
    first: Option<Span>,
}

impl ValidateError {
    //! Construction

    /// Creates a new [ValidateError].
    pub const fn new(span: Span, reason: ValidateErrorReason) -> Self {
        Self {
            span,
            reason,
            first: None,
        }
    }

    /// Creates the error of a name at the `span` that breaks a naming rule, with the `message`.
    pub const fn invalid_name(span: Span, message: &'static str) -> Self {
        Self::new(span, ValidateErrorReason::InvalidName { message })
    }

    /// Sets the span of the `first` element that a duplicate repeats. Returns the error itself.
    pub const fn with_first(mut self, first: Option<Span>) -> Self {
        self.first = first;
        self
    }
}

impl ValidateError {
    //! Properties

    /// Gets the source span.
    pub const fn span(&self) -> Span {
        self.span
    }

    /// Gets the reason.
    pub const fn reason(&self) -> &ValidateErrorReason {
        &self.reason
    }

    /// Gets the span of the first element that a duplicate repeats.
    #[must_use]
    pub const fn first(&self) -> Option<Span> {
        self.first
    }
}

impl ValidateError {
    //! Report

    /// Gets the label under the span.
    ///
    /// # Note
    /// - An unknown type is labeled with its suggestion.
    /// - Any other error has an empty label.
    pub fn label(&self) -> String {
        match &self.reason {
            ValidateErrorReason::UnknownType {
                suggestion: Some(suggestion),
                ..
            } => format!("did you mean `{suggestion}`?"),
            _ => String::default(),
        }
    }

    /// Gets the label under the span of the first element.
    pub const fn first_label(&self) -> &'static str {
        match self.reason {
            ValidateErrorReason::Tree(TreeError::ImportNameConflict { .. }) => "imported here",
            ValidateErrorReason::Tree(
                TreeError::ReservedTagNumber { .. } | TreeError::ReservedName { .. },
            ) => "reserved here",
            ValidateErrorReason::Tree(
                TreeError::DuplicateReserved { .. } | TreeError::OverlappingReserved { .. },
            ) => "first reserved here",
            _ => "first used here",
        }
    }

    /// Creates the report of the error.
    ///
    /// # Note
    /// - A duplicate also points at the first element, and an unknown type at its suggestion.
    ///
    /// # Panics
    /// Panics if the error isn't from the `source`.
    pub fn report(&self, file_name: &str, source: &str) -> Report {
        let report: Report = self.span.to_report(
            self.reason.code(),
            self.reason.to_string().as_str(),
            self.label().as_str(),
            file_name,
            source,
        );
        match self.first {
            Some(first) => report.with_entry(first.to_token_info(
                Severity::Info,
                self.first_label(),
                file_name,
                source,
            )),
            None => report,
        }
    }
}

impl std::error::Error for ValidateError {}

impl Display for ValidateError {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        Display::fmt(&self.reason, f)
    }
}
