use crate::CompileError;
use lex::lexer::Span;
use serde_norway::Error;

impl CompileError {
    //! Config File Span

    /// Gets the span of the `error` in the `source` of its config file, if it has a place in it.
    ///
    /// # Note
    /// - The span is from the place of the error to the end of its line.
    pub(crate) fn config_file_span(&self, source: &str, error: &Error) -> Option<Span> {
        let location: serde_norway::Location = error.location()?;
        let line: &str = source.lines().nth(location.line().checked_sub(1)?)?;
        let column: usize = location.column().checked_sub(1)?;
        let (start, _): (usize, char) = line.char_indices().nth(column)?;
        let line_offset: usize = line.as_ptr() as usize - source.as_ptr() as usize;
        let len: usize = line[start..].trim_end().len();
        Some(Span::new((line_offset + start) as u32, len as u32))
    }
}
