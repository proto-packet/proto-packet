use crate::{
    DefinitionFinder, DocFinder, FoldingRangeFinder, ImportOrganizer, IndexedFile,
    KeywordCompleter, LineIndex, MemberRenamer, OutlineBuilder, ProjectIndex, QuickFixer,
    ReferenceFinder, SchemaFileChecker, SemanticTokenizer, SymbolFinder, TypeCompleter,
};
use lex::lexer::Span;
use lsp_types::{Position, Range, SemanticToken, Uri};
use std::path::{Path, PathBuf};
use std::str::FromStr;

/// Exercises the language server analysis helpers on arbitrary `source` text.
#[doc(hidden)]
pub fn fuzz_source(source: &str, line: u32, character: u32) {
    let lines: LineIndex<'_> = LineIndex::new(source);
    let position: Position = Position::new(line, character);
    let offset: usize = lines.offset(position);
    assert!(source.is_char_boundary(offset));

    let range: Range = Range::new(position, position);
    let span: Span = lines.span(range);
    assert!(source.is_char_boundary(span.offset() as usize));
    assert!(source.is_char_boundary(span.end() as usize));
    let _ = lines.range(span);

    let uri: Uri = Uri::from_str("file:///fuzz.pps").expect("the URI is valid");
    let _ = SchemaFileChecker::new(&uri, source).check();

    let path_buf: PathBuf = PathBuf::from("/fuzz.pps");
    let index: ProjectIndex = ProjectIndex::single(path_buf.clone(), source.to_string());
    let path: &Path = path_buf.as_path();
    let Some(file): Option<&IndexedFile> = index.file(path) else {
        return;
    };

    let tokens: Vec<SemanticToken> = SemanticTokenizer::new(&index).tokens(path);
    let mut token_line: u32 = 0;
    let mut token_start: u32 = 0;
    let mut prev_end: u32 = 0;
    for token in &tokens {
        if token.delta_line > 0 {
            token_line = token_line
                .checked_add(token.delta_line)
                .expect("the line fits in a u32");
            token_start = 0;
            prev_end = 0;
        }
        token_start = token_start
            .checked_add(token.delta_start)
            .expect("the start fits in a u32");
        assert!(token_start >= prev_end);
        prev_end = token_start
            .checked_add(token.length)
            .expect("the end fits in a u32");
        let start_offset: usize = lines.offset(Position::new(token_line, token_start));
        let end_offset: usize = lines.offset(Position::new(token_line, prev_end));
        assert!(source.is_char_boundary(start_offset));
        assert!(source.is_char_boundary(end_offset));
        assert!(start_offset <= end_offset);
    }

    let _ = OutlineBuilder::new(source, &lines).build(file.tree());
    let _ = FoldingRangeFinder::new(source, &lines, true).find(file.tree());
    let _ = FoldingRangeFinder::new(source, &lines, false).find(file.tree());
    let _ = DefinitionFinder::new(&index).find(path, offset);
    let _ = DocFinder::new(&index).find(path, offset);
    let _ = TypeCompleter::new(&index).complete(path, offset);
    let _ = KeywordCompleter::new(file).complete(offset);
    let _ = QuickFixer::new(&index, &[]).fixes(path, span);
    let _ = ImportOrganizer::new(&index, &[]).organize(path);
    let _ = MemberRenamer::new(file).name_at(offset);
    let _ = MemberRenamer::new(file).rename(offset, "renamed");
    if let Some((_, qualified)) = file.target_at(offset) {
        let _ = ReferenceFinder::new(&index).find(qualified.as_str());
        let _ = ReferenceFinder::new(&index).rename(qualified.as_str(), "Renamed");
    }
    let _ = SymbolFinder::new(vec![file]).find("");
}
