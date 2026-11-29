use clerr::{Code, Report, Severity, TokenInfo};
use lex::lexer::Span;
use std::ops::Range;

/// Creates the report of an error at the `span`, with the `message` & the `label` under the span.
///
/// # Panics
/// Panics if the `span` is not valid in the `source`.
pub fn span_report(
    span: Span,
    code: &'static str,
    message: &str,
    label: &str,
    file_name: &str,
    source: &str,
) -> Report {
    let info: TokenInfo<'_> = span_info(Severity::Error, span, label, file_name, source);
    Report::from(Code::error(code, message)).with_entry(info)
}

/// Creates the token info of the `span`, with the `label` under it.
///
/// # Panics
/// Panics if the `span` is not valid in the `source`.
pub fn span_info<'a>(
    severity: Severity,
    span: Span,
    label: &'a str,
    file_name: &'a str,
    source: &'a str,
) -> TokenInfo<'a> {
    let range: Range<usize> = span.offset() as usize..span.end() as usize;
    TokenInfo::from_source(severity, file_name, source, range, label)
}
