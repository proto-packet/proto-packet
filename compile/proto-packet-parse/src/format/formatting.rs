use crate::{ConfigTree, ImportTree, Kind, ReservedTree, SchemaFormatter};
use lex::lexer::Token;

/// The formatting of the tokens of one schema file.
pub(crate) struct Formatting<'a> {
    source: &'a str,
    tokens: &'a [Token<Kind>],
    out: String,
    depth: usize,
    is_line_ended: bool,
    previous: Option<Token<Kind>>,
    previous_code: Option<Token<Kind>>,
    is_code_line: bool,
    statement: Statement,
    newlines: usize,
}

/// A kind of statement in the body of a type, whose group has a blank line after it.
#[derive(Copy, Clone, Eq, PartialEq, Debug)]
enum Statement {
    /// A config statement.
    Config,

    /// A reserved statement.
    Reserved,

    /// Any other statement. (ex: a member)
    Other,
}

impl<'a> Formatting<'a> {
    //! Construction

    /// Creates a new [Formatting] of the `tokens` of the `source`.
    pub(crate) fn new(source: &'a str, tokens: &'a [Token<Kind>]) -> Self {
        Self {
            source,
            tokens,
            out: String::with_capacity(source.len()),
            depth: 0,
            is_line_ended: false,
            previous: None,
            previous_code: None,
            is_code_line: false,
            statement: Statement::Other,
            newlines: 0,
        }
    }
}

impl Formatting<'_> {
    //! Format

    /// Formats the tokens.
    pub(crate) fn format(mut self) -> String {
        for (index, token) in self.tokens.iter().copied().enumerate() {
            let text: &str = token.span().text(self.source);
            match token.kind() {
                Kind::Whitespace => self.newlines += text.matches('\n').count(),
                Kind::EndOfFile => {}
                Kind::LineComment => {
                    self.add_comment(index, token);
                    self.newlines = usize::from(text.ends_with('\n'));
                }
                _ => {
                    self.add_token(index, token);
                    self.newlines = 0;
                }
            }
        }
        if !self.out.is_empty() {
            self.out.push('\n');
        }
        self.out
    }

    /// Adds the comment `token` at the `index`.
    ///
    /// # Note
    /// - A comment on the line of the token before it stays at the end of that line.
    /// - A comment on its own line is part of the statement after it, for the blank lines.
    fn add_comment(&mut self, index: usize, token: Token<Kind>) {
        let is_trailing: bool = self.newlines == 0
            && self
                .previous
                .is_some_and(|previous: Token<Kind>| previous.kind() != Kind::LineComment);
        if is_trailing {
            self.out.push(' ');
        } else {
            let next: Option<usize> = self.next_code_index(index);
            let statement: Statement =
                next.map_or(Statement::Other, |next: usize| self.statement_at(next));
            let is_import: bool = next.is_some_and(|next: usize| {
                self.tokens[next].span().text(self.source) == ImportTree::KEYWORD
            });
            self.start_line(token, statement, is_import);
        }
        self.out
            .push_str(token.span().text(self.source).trim_ascii_end());
        self.is_line_ended = true;
        self.previous = Some(token);
    }

    /// Adds the `token` at the `index`, which isn't whitespace or a comment.
    ///
    /// # Note
    /// - A `{` starts a block, which its `}` ends, so the lines between are indented once more.
    fn add_token(&mut self, index: usize, token: Token<Kind>) {
        let kind: Kind = token.kind();
        if kind == Kind::RBrace {
            self.depth = self.depth.saturating_sub(1);
        }
        let statement: Statement = self.statement_at(index);
        if self.is_line_ended || self.out.is_empty() {
            let is_import: bool = token.span().text(self.source) == ImportTree::KEYWORD;
            self.start_line(token, statement, is_import);
        } else if self.is_spaced(kind) {
            self.out.push(' ');
        }
        if self.is_statement_start() {
            self.statement = statement;
        }
        self.out.push_str(token.span().text(self.source));
        if kind == Kind::LBrace {
            self.depth += 1;
        }
        self.is_code_line = true;
        self.is_line_ended = self.is_line_end(index, kind);
        self.previous = Some(token);
        self.previous_code = Some(token);
    }

    /// Checks if the token of the `kind` at the `index` ends its line.
    ///
    /// # Note
    /// - A `{` opens a block, unless the block is empty. (ex: `struct Empty {}`)
    /// - A `}` ends its line, unless a `;` ends the member of its block. (ex: a config block)
    fn is_line_end(&self, index: usize, kind: Kind) -> bool {
        match kind {
            Kind::LBrace => self.next_kind(index) != Some(Kind::RBrace),
            Kind::RBrace => self.next_kind(index) != Some(Kind::Semi),
            Kind::Semi => true,
            _ => false,
        }
    }
}

impl Formatting<'_> {
    //! Lines

    /// Starts a new line for the `token`, after a blank line if one belongs before it.
    ///
    /// # Note
    /// - The `token` starts the `statement`, when it starts a config or a reserved statement.
    fn start_line(&mut self, token: Token<Kind>, statement: Statement, is_import: bool) {
        if !self.out.is_empty() {
            self.out.push('\n');
            let is_blank: bool = self.newlines > 1 || self.is_blank_forced(statement, is_import);
            if token.kind() != Kind::RBrace && is_blank {
                self.out.push('\n');
            }
        }
        self.is_code_line = false;
        for _ in 0..self.depth {
            self.out.push_str(SchemaFormatter::INDENT);
        }
    }

    /// Checks if a blank line is always before the line starting the `statement`.
    ///
    /// # Note
    /// - A blank line is after the imports and between the type declarations of the file.
    /// - A blank line is after the config and the reserved statements of a type.
    /// - A blank line is forced only after a line of code, so a comment keeps its statement.
    fn is_blank_forced(&self, statement: Statement, is_import: bool) -> bool {
        if !self.is_code_line {
            return false;
        }
        if self.depth > 0 {
            return self.depth == 1
                && self.statement != Statement::Other
                && self.statement != statement;
        }
        match self.previous_code.map(Token::kind) {
            Some(Kind::RBrace) => true,
            Some(Kind::Semi) => !is_import,
            _ => false,
        }
    }

    /// Checks if a space is between the previous token and a token of the `kind` on one line.
    fn is_spaced(&self, kind: Kind) -> bool {
        let Some(previous) = self.previous else {
            return false;
        };
        let is_tight_before: bool = matches!(
            kind,
            Kind::Semi
                | Kind::Comma
                | Kind::Colon
                | Kind::Dot
                | Kind::LAngle
                | Kind::RAngle
                | Kind::RBracket
                | Kind::RBrace
        );
        let is_tight_after: bool = matches!(
            previous.kind(),
            Kind::Dot | Kind::LAngle | Kind::LBracket | Kind::RBracket
        );
        !is_tight_before && !is_tight_after
    }
}

impl Formatting<'_> {
    //! Tokens

    /// Gets the kind of the token after the one at the `index`, which isn't whitespace.
    fn next_kind(&self, index: usize) -> Option<Kind> {
        self.tokens[index + 1..]
            .iter()
            .find(|token: &&Token<Kind>| token.kind() != Kind::Whitespace)
            .map(|token: &Token<Kind>| token.kind())
    }

    /// Gets the index of the next token after the `index` that isn't whitespace or a comment.
    fn next_code_index(&self, index: usize) -> Option<usize> {
        self.tokens[index + 1..]
            .iter()
            .position(|token: &Token<Kind>| {
                !matches!(token.kind(), Kind::Whitespace | Kind::LineComment)
            })
            .map(|position: usize| index + 1 + position)
    }

    /// Gets the statement the token at the `index` starts.
    ///
    /// # Note
    /// - A keyword starts its statement when a name follows it, or a tag number for `reserved`.
    /// - So a field can be named `config` or `reserved`.
    fn statement_at(&self, index: usize) -> Statement {
        let next: Option<Kind> = self
            .next_code_index(index)
            .map(|next: usize| self.tokens[next].kind());
        match self.tokens[index].span().text(self.source) {
            ConfigTree::KEYWORD if next == Some(Kind::Ident) => Statement::Config,
            ReservedTree::KEYWORD if matches!(next, Some(Kind::Ident | Kind::Digits)) => {
                Statement::Reserved
            }
            _ => Statement::Other,
        }
    }

    /// Checks if the next token starts a statement, which is after a `;`, a `{` or a `}`.
    fn is_statement_start(&self) -> bool {
        matches!(
            self.previous_code.map(Token::kind),
            None | Some(Kind::Semi | Kind::LBrace | Kind::RBrace)
        )
    }
}
