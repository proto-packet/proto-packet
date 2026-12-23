use crate::Command;
use clerr::Report;
use proto_packet_lsp::{LanguageServer, LspError};

impl Command {
    //! Lsp

    /// Runs the language server on the standard input and output.
    pub(crate) fn lsp(&self) -> Result<(), Vec<Report>> {
        LanguageServer::serve_stdio().map_err(|error: LspError| vec![error.report()])
    }
}
