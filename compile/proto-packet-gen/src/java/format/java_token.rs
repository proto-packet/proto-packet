/// A token of a line of Java code.
///
/// # Note
/// - A word holds the type arguments and the `[]` right after it. (ex: `Codec<List<String>>`)
#[derive(Clone, Debug)]
pub(crate) struct JavaToken {
    /// The kind.
    pub(crate) kind: TokenKind,

    /// The text.
    pub(crate) text: String,

    /// The byte offset of the start in the line.
    pub(crate) start: usize,

    /// The byte offset of the end in the line.
    pub(crate) end: usize,
}

/// The kind of a [JavaToken].
#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub(crate) enum TokenKind {
    /// A name or a keyword.
    Word,

    /// A number, a string or a char.
    Literal,

    /// An operator or a separator.
    Op,
}

impl JavaToken {
    //! Constants

    /// The operators, the longest first.
    const OPS: &'static [&'static str] = &[
        ">>>=", "<<=", ">>=", ">>>", "...", "->", "::", "++", "--", "&&", "||", "==", "!=", "<=",
        ">=", "+=", "-=", "*=", "/=", "%=", "&=", "|=", "^=", "<<", ">>",
    ];
}

impl JavaToken {
    //! Lexing

    /// Lexes the `line`. Returns `None` when it has a comment or text that isn't code.
    pub(crate) fn lex(line: &str) -> Option<Vec<JavaToken>> {
        let bytes: &[u8] = line.as_bytes();
        let mut tokens: Vec<JavaToken> = Vec::default();
        let mut i: usize = 0;
        while i < bytes.len() {
            let c: u8 = bytes[i];
            let (kind, end): (TokenKind, usize) = if c == b' ' {
                i += 1;
                continue;
            } else if c == b'/' && matches!(bytes.get(i + 1), Some(b'/' | b'*')) {
                return None;
            } else if Self::is_word_start(c) {
                (TokenKind::Word, Self::word_end(bytes, i))
            } else if c.is_ascii_digit() {
                (TokenKind::Literal, Self::number_end(bytes, i))
            } else if c == b'"' || c == b'\'' {
                (TokenKind::Literal, Self::quoted_end(bytes, i)?)
            } else {
                (TokenKind::Op, Self::op_end(line, i))
            };
            tokens.push(JavaToken {
                kind,
                text: line[i..end].to_string(),
                start: i,
                end,
            });
            i = end;
        }
        Some(tokens)
    }

    /// Checks if the byte `c` starts a word.
    fn is_word_start(c: u8) -> bool {
        c.is_ascii_alphabetic() || c == b'_' || c == b'$' || c >= 0x80
    }

    /// Checks if the byte `c` continues a word.
    fn is_word_part(c: u8) -> bool {
        Self::is_word_start(c) || c.is_ascii_digit()
    }

    /// Gets the end of the word that starts at the `start`, with its type arguments and its `[]`.
    fn word_end(bytes: &[u8], start: usize) -> usize {
        let mut end: usize = start;
        while end < bytes.len() && Self::is_word_part(bytes[end]) {
            end += 1;
        }
        if bytes.get(end) == Some(&b'<')
            && let Some(args_end) = Self::type_args_end(bytes, end)
        {
            end = args_end;
        }
        while bytes.get(end) == Some(&b'[') && bytes.get(end + 1) == Some(&b']') {
            end += 2;
        }
        end
    }

    /// Gets the end of the type arguments that start at the `start`, if they are type arguments.
    fn type_args_end(bytes: &[u8], start: usize) -> Option<usize> {
        let mut depth: usize = 0;
        for (i, c) in bytes.iter().enumerate().skip(start) {
            match c {
                b'<' => depth += 1,
                b'>' => {
                    depth -= 1;
                    if depth == 0 {
                        return Some(i + 1);
                    }
                }
                b'.' | b',' | b'?' | b' ' | b'[' | b']' => {}
                c if Self::is_word_part(*c) => {}
                _ => return None,
            }
        }
        None
    }

    /// Gets the end of the number that starts at the `start`.
    fn number_end(bytes: &[u8], start: usize) -> usize {
        let mut end: usize = start;
        while end < bytes.len() {
            let c: u8 = bytes[end];
            let is_exponent_sign: bool = (c == b'-' || c == b'+')
                && matches!(bytes[end - 1], b'e' | b'E')
                && !bytes[start..end].starts_with(b"0x");
            let is_point: bool = c == b'.' && bytes.get(end + 1).is_some_and(u8::is_ascii_digit);
            if Self::is_word_part(c) || is_point || is_exponent_sign {
                end += 1;
            } else {
                break;
            }
        }
        end
    }

    /// Gets the end of the string or the char that starts at the `start`.
    fn quoted_end(bytes: &[u8], start: usize) -> Option<usize> {
        let quote: u8 = bytes[start];
        let mut i: usize = start + 1;
        while i < bytes.len() {
            match bytes[i] {
                b'\\' => i += 2,
                c if c == quote => return Some(i + 1),
                _ => i += 1,
            }
        }
        None
    }

    /// Gets the end of the operator that starts at the `start` of the `line`.
    fn op_end(line: &str, start: usize) -> usize {
        let rest: &str = &line[start..];
        for op in Self::OPS {
            if rest.starts_with(op) {
                return start + op.len();
            }
        }
        start + rest.chars().next().map(char::len_utf8).unwrap_or(1)
    }
}

impl JavaToken {
    //! Properties

    /// Checks if the token is the word or the operator with the `text`.
    pub(crate) fn is(&self, text: &str) -> bool {
        self.kind != TokenKind::Literal && self.text == text
    }

    /// Checks if the token is a word.
    pub(crate) fn is_word(&self) -> bool {
        self.kind == TokenKind::Word
    }
}
