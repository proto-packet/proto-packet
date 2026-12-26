use crate::{
    ConfigTree, EnumTree, ImportTree, Kind, MessageTree, ParseError, ParseErrorReason,
    ReservedItemTree, ReservedTree, ServiceCallTree, ServiceTree, StructTree, TypeDecTree,
    TypeTagTree, VariantTree, find_rejected_character, parser,
};
use lex::parser::Parser;

/// A parsed schema file.
#[must_use]
#[derive(Clone, Eq, PartialEq, Debug)]
pub struct SchemaFileTree {
    /// The imports.
    pub imports: Vec<ImportTree>,

    /// The type declarations.
    pub type_decs: Vec<TypeDecTree>,
}

impl SchemaFileTree {
    //! Constants

    /// The keywords of the schema language.
    ///
    /// # Note
    /// - A keyword is lexed as a name, so it is a keyword only where the grammar has one.
    /// - So a field or a case can be named like a keyword. (ex: `config: u8;`)
    pub const KEYWORDS: [&'static str; 17] = [
        ImportTree::KEYWORD,
        ImportTree::AS_KEYWORD,
        StructTree::KEYWORD,
        MessageTree::KEYWORD,
        EnumTree::KEYWORD,
        VariantTree::KEYWORD,
        ServiceTree::KEYWORD,
        TypeDecTree::DEPRECATED_KEYWORD,
        ConfigTree::KEYWORD,
        ReservedTree::KEYWORD,
        ReservedItemTree::TO_KEYWORD,
        TypeTagTree::BOX_KEYWORD,
        TypeTagTree::SET_KEYWORD,
        TypeTagTree::MAP_KEYWORD,
        TypeTagTree::OPTION_KEYWORD,
        TypeTagTree::FIXED_KEYWORD,
        ServiceCallTree::RETURNS_KEYWORD,
    ];
}

impl SchemaFileTree {
    //! Properties

    /// Gets the import of the type with the `qualified_name` in the `source`.
    pub fn import_with_name(&self, source: &str, qualified_name: &str) -> Option<&ImportTree> {
        self.imports
            .iter()
            .find(|import: &&ImportTree| import.name.to_text(source) == qualified_name)
    }

    /// Gets the type declaration with the `type_name` in the `source`.
    pub fn type_dec_with_name(&self, source: &str, type_name: &str) -> Option<&TypeDecTree> {
        self.type_decs
            .iter()
            .find(|type_dec: &&TypeDecTree| type_dec.type_name().text(source) == type_name)
    }
}

impl SchemaFileTree {
    //! Parse

    /// Parses the `source` of a schema file.
    pub fn parse_source(source: &str) -> Result<Self, Vec<ParseError>> {
        let mut p: Parser<'_, Kind> = parser(source);
        Self::parse(&mut p)
    }

    /// Parses the `source` of a schema file, keeping the parts without errors. Returns the errors.
    ///
    /// # Note
    /// - An editor uses the parts of a file that is being written. (ex: to complete a name)
    pub fn parse_source_partial(source: &str) -> (Self, Vec<ParseError>) {
        let mut p: Parser<'_, Kind> = parser(source);
        Self::parse_partial(&mut p)
    }

    /// Parses a schema file to the end of the tokens.
    pub fn parse(p: &mut Parser<'_, Kind>) -> Result<Self, Vec<ParseError>> {
        let (tree, errors): (Self, Vec<ParseError>) = Self::parse_partial(p);
        if errors.is_empty() {
            Ok(tree)
        } else {
            Err(errors)
        }
    }

    /// Parses a schema file to the end of the tokens, keeping the parts without errors.
    ///
    /// Returns the errors.
    ///
    /// # Note
    /// - After an error the parser goes on after the import, the member or the type declaration.
    /// - The first character that is rejected even in a comment is an error, before the others.
    pub fn parse_partial(p: &mut Parser<'_, Kind>) -> (Self, Vec<ParseError>) {
        let mut errors: Vec<ParseError> = Vec::default();
        let imports: Vec<ImportTree> = Self::parse_imports(p, &mut errors);
        let type_decs: Vec<TypeDecTree> = Self::parse_type_decs(p, &mut errors);
        if let Some(error) = find_rejected_character(p.source())
            && !errors.contains(&error)
        {
            errors.insert(0, error);
        }
        (Self { imports, type_decs }, errors)
    }

    /// Parses the imports at the start of the file.
    fn parse_imports(p: &mut Parser<'_, Kind>, errors: &mut Vec<ParseError>) -> Vec<ImportTree> {
        let mut imports: Vec<ImportTree> = Vec::default();
        while p.check_text(Kind::Ident, ImportTree::KEYWORD) {
            match ImportTree::parse(p) {
                Ok(import) => imports.push(import),
                Err(error) => {
                    errors.push(error);
                    Self::skip_import(p);
                }
            }
        }
        imports
    }

    /// Parses the type declarations after the imports.
    fn parse_type_decs(p: &mut Parser<'_, Kind>, errors: &mut Vec<ParseError>) -> Vec<TypeDecTree> {
        let mut type_decs: Vec<TypeDecTree> = Vec::default();
        while !p.check(Kind::EndOfFile) {
            if p.check_text(Kind::Ident, ImportTree::KEYWORD) {
                Self::skip_late_import(p, errors);
                continue;
            }
            let start: u32 = p.peek().span().offset();
            match TypeDecTree::parse(p, errors) {
                Ok(type_dec) => type_decs.push(type_dec),
                Err(error) => {
                    errors.push(error);
                    Self::skip_type_dec(p, start);
                }
            }
        }
        type_decs
    }

    /// Adds the error of an import after a type declaration to the `errors`, and skips the import.
    fn skip_late_import(p: &mut Parser<'_, Kind>, errors: &mut Vec<ParseError>) {
        errors.push(ParseError::new(
            p.peek().span(),
            ParseErrorReason::ImportAfterTypeDeclaration,
        ));
        p.advance();
        Self::skip_import(p);
    }

    /// Skips the rest of an import after an error.
    ///
    /// # Note
    /// - Skipping stops after the next `;`, at the next import or type declaration, or at the end.
    fn skip_import(p: &mut Parser<'_, Kind>) {
        while !p.check(Kind::Semi)
            && !p.check(Kind::EndOfFile)
            && !p.check_text(Kind::Ident, ImportTree::KEYWORD)
            && !TypeDecTree::is_next(p)
        {
            p.advance();
        }
        p.accept(Kind::Semi);
    }

    /// Skips the rest of a type declaration after an error starting at `start`.
    ///
    /// # Note
    /// - Skipping stops past its body, at the next type declaration or at the end of the file.
    fn skip_type_dec(p: &mut Parser<'_, Kind>, start: u32) {
        let mut depth: usize = 0;
        loop {
            if depth == 0 && p.peek().span().offset() > start && TypeDecTree::is_next(p) {
                return;
            }
            match p.peek().kind() {
                Kind::EndOfFile => return,
                Kind::LBrace => depth += 1,
                Kind::RBrace => depth = depth.saturating_sub(1),
                _ => {}
            }
            p.advance();
        }
    }
}
