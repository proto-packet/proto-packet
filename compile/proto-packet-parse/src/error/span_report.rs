use crate::is_rejected;
use clerr::{Code, Report, Severity, TokenInfo};
use lex::lexer::Span;
use std::ops::Range;

/// The reports of the errors at a span.
pub trait SpanReport {
    /// Converts the span to the report of an error, with the `message` and the `label` under it.
    ///
    /// # Note
    /// - A character that a schema file can't have is shown as `\u{FFFD}` in its line.
    ///
    /// # Panics
    /// Panics if the span is not valid in the `source`.
    fn to_report(
        self,
        code: &'static str,
        message: &str,
        label: &str,
        file_name: &str,
        source: &str,
    ) -> Report;

    /// Converts the span to its token info, with the `label` under it.
    ///
    /// # Panics
    /// Panics if the span is not valid in the `source`.
    fn to_token_info<'a>(
        self,
        severity: Severity,
        label: &'a str,
        file_name: &'a str,
        source: &'a str,
    ) -> TokenInfo<'a>;
}

impl SpanReport for Span {
    fn to_report(
        self,
        code: &'static str,
        message: &str,
        label: &str,
        file_name: &str,
        source: &str,
    ) -> Report {
        let info: TokenInfo<'_> = self.to_token_info(Severity::Error, label, file_name, source);
        let line_text: String = info.line_text.replace(is_rejected, "\u{FFFD}");
        let line_text: &str = line_text.as_str();
        Report::from(Code::error(code, message)).with_entry(TokenInfo { line_text, ..info })
    }

    fn to_token_info<'a>(
        self,
        severity: Severity,
        label: &'a str,
        file_name: &'a str,
        source: &'a str,
    ) -> TokenInfo<'a> {
        let range: Range<usize> = self.offset() as usize..self.end() as usize;
        TokenInfo::from_source(severity, file_name, source, range, label)
    }
}
