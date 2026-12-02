use crate::language_server::LanguageServer;
use crate::{ProjectIndex, SemanticTokenizer};
use lsp_types::{SemanticToken, SemanticTokens, SemanticTokensParams, SemanticTokensResult};
use std::path::PathBuf;

impl LanguageServer {
    //! Semantic Tokens

    /// Gets the semantic tokens of the open file of the `params`. (see [SemanticTokenizer])
    pub(super) fn semantic_tokens(
        &self,
        params: SemanticTokensParams,
    ) -> Option<SemanticTokensResult> {
        let (path, index): (PathBuf, ProjectIndex) = self.file_index(&params.text_document.uri)?;
        let data: Vec<SemanticToken> = SemanticTokenizer::new(&index).tokens(path.as_path());
        Some(SemanticTokensResult::Tokens(SemanticTokens {
            result_id: None,
            data,
        }))
    }
}
