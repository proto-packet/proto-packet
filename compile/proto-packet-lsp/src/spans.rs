use lex::lexer::Span;

/// Checks if the `span` holds the byte `offset`, where a span holds the offset at its end.
pub(crate) fn span_holds(span: Span, offset: usize) -> bool {
    span.offset() as usize <= offset && offset <= span.end() as usize
}

/// Checks if the spans `a` and `b` overlap, where a span overlaps an empty span at its end.
pub(crate) fn spans_overlap(a: Span, b: Span) -> bool {
    a.offset() <= b.end() && b.offset() <= a.end()
}
