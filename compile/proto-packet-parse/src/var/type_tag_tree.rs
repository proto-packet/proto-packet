use crate::{
    Kind, NameTree, ParseError, ParseErrorReason, expect, expect_keyword, is_keyword_next,
};
use lex::lexer::{Span, Token};
use lex::parser::Parser;

/// A parsed type tag.
#[must_use]
#[derive(Clone, Eq, PartialEq, Debug)]
pub enum TypeTagTree {
    /// A named type. (ex: `bool` or `the.mod.path.TypeName`)
    Name(NameTree),

    /// A list type. (ex: `[]u8`)
    List {
        /// The `[` of the list.
        open: Span,

        /// The `]` of the list.
        close: Span,

        /// The base element type.
        base: Box<TypeTagTree>,
    },

    /// An array type. (ex: `[16]u8`)
    Array {
        /// The `[` of the array.
        open: Span,

        /// The number of elements.
        len: Span,

        /// The `]` of the array.
        close: Span,

        /// The base element type.
        base: Box<TypeTagTree>,
    },

    /// A set type. (ex: `set<string>`)
    Set {
        /// The `set` keyword.
        set: Span,

        /// The base type tag.
        base: Box<TypeTagTree>,

        /// The `>` of the set.
        close: Span,
    },

    /// A map type. (ex: `map<string, u8>`)
    Map {
        /// The `map` keyword.
        map: Span,

        /// The type tag of the keys.
        key: Box<TypeTagTree>,

        /// The type tag of the values.
        value: Box<TypeTagTree>,

        /// The `>` of the map.
        close: Span,
    },

    /// An option type. (ex: `option<u8>`)
    Option {
        /// The `option` keyword.
        option: Span,

        /// The base type tag.
        base: Box<TypeTagTree>,

        /// The `>` of the option.
        close: Span,
    },

    /// A fixed-point decimal type. (ex: `fixed<10, 2>`)
    Fixed {
        /// The `fixed` keyword.
        fixed: Span,

        /// The number of digits.
        precision: Span,

        /// The number of digits after the point.
        scale: Span,

        /// The `>` of the type.
        close: Span,
    },
}

impl TypeTagTree {
    //! Constants

    /// The keyword in front of the type tag of a boxed field or case.
    pub const BOX_KEYWORD: &'static str = "box";

    /// The keyword that starts a set type.
    pub const SET_KEYWORD: &'static str = "set";

    /// The keyword that starts a map type.
    pub const MAP_KEYWORD: &'static str = "map";

    /// The keyword that starts an option type.
    pub const OPTION_KEYWORD: &'static str = "option";

    /// The keyword that starts a fixed-point decimal type.
    pub const FIXED_KEYWORD: &'static str = "fixed";

    /// The maximum nesting depth of a type tag.
    pub const MAX_DEPTH: usize = 64;
}

impl TypeTagTree {
    //! Properties

    /// Gets the span from the start of the type tag to its end.
    pub fn span(&self) -> Span {
        match self {
            Self::Name(name) => name.span(),
            Self::List { open, base, .. } | Self::Array { open, base, .. } => {
                open.combine(base.span())
            }
            Self::Set { set, close, .. } => set.combine(*close),
            Self::Map { map, close, .. } => map.combine(*close),
            Self::Option { option, close, .. } => option.combine(*close),
            Self::Fixed { fixed, close, .. } => fixed.combine(*close),
        }
    }

    /// Gets each name in the type tag, in order. (ex: `u8` and `Point` in `map<u8, Point>`)
    pub fn names(&self) -> Vec<&NameTree> {
        match self {
            Self::Name(name) => vec![name],
            Self::List { base, .. }
            | Self::Array { base, .. }
            | Self::Set { base, .. }
            | Self::Option { base, .. } => base.names(),
            Self::Map { key, value, .. } => {
                let mut names: Vec<&NameTree> = key.names();
                names.extend(value.names());
                names
            }
            Self::Fixed { .. } => Vec::default(),
        }
    }
}

impl TypeTagTree {
    //! Parse

    /// Parses a type tag.
    pub fn parse(p: &mut Parser<'_, Kind>) -> Result<Self, ParseError> {
        Self::parse_depth(p, 0)
    }

    /// Parses a type tag at the nesting `depth`.
    fn parse_depth(p: &mut Parser<'_, Kind>, depth: usize) -> Result<Self, ParseError> {
        if depth > Self::MAX_DEPTH {
            return Err(ParseError::new(
                p.peek().span(),
                ParseErrorReason::TypeTagTooDeep,
            ));
        }
        if p.check(Kind::LBracket) {
            Self::parse_list(p, depth)
        } else if is_keyword_next(p, Self::SET_KEYWORD) {
            Self::parse_set(p, depth)
        } else if is_keyword_next(p, Self::MAP_KEYWORD) {
            Self::parse_map(p, depth)
        } else if is_keyword_next(p, Self::OPTION_KEYWORD) {
            Self::parse_option(p, depth)
        } else if is_keyword_next(p, Self::FIXED_KEYWORD) {
            Self::parse_fixed(p)
        } else if is_keyword_next(p, Self::BOX_KEYWORD) {
            Err(ParseError::new(
                p.peek().span(),
                ParseErrorReason::MisplacedBox,
            ))
        } else {
            let name: NameTree = NameTree::parse(p, ParseErrorReason::ExpectedTypeTag)?;
            Ok(Self::Name(name))
        }
    }

    /// Parses a list type or an array type.
    fn parse_list(p: &mut Parser<'_, Kind>, depth: usize) -> Result<Self, ParseError> {
        let open: Span = expect(p, Kind::LBracket, ParseErrorReason::ExpectedTypeTag)?;
        let len: Option<Span> = p.accept(Kind::Digits).map(|len: Token<Kind>| len.span());
        let close: Span = expect(p, Kind::RBracket, ParseErrorReason::ExpectedCloseBracket)?;
        let base: Box<Self> = Box::new(Self::parse_depth(p, depth + 1)?);
        Ok(match len {
            Some(len) => Self::Array {
                open,
                len,
                close,
                base,
            },
            None => Self::List { open, close, base },
        })
    }

    /// Parses a set type.
    fn parse_set(p: &mut Parser<'_, Kind>, depth: usize) -> Result<Self, ParseError> {
        let set: Span = expect_keyword(p, Self::SET_KEYWORD, ParseErrorReason::ExpectedTypeTag)?;
        expect(p, Kind::LAngle, ParseErrorReason::ExpectedOpenAngle)?;
        let base: Box<Self> = Box::new(Self::parse_depth(p, depth + 1)?);
        let close: Span = expect(p, Kind::RAngle, ParseErrorReason::ExpectedCloseAngle)?;
        Ok(Self::Set { set, base, close })
    }

    /// Parses a map type.
    fn parse_map(p: &mut Parser<'_, Kind>, depth: usize) -> Result<Self, ParseError> {
        let map: Span = expect_keyword(p, Self::MAP_KEYWORD, ParseErrorReason::ExpectedTypeTag)?;
        expect(p, Kind::LAngle, ParseErrorReason::ExpectedOpenAngle)?;
        let key: Box<Self> = Box::new(Self::parse_depth(p, depth + 1)?);
        expect(p, Kind::Comma, ParseErrorReason::ExpectedComma)?;
        let value: Box<Self> = Box::new(Self::parse_depth(p, depth + 1)?);
        let close: Span = expect(p, Kind::RAngle, ParseErrorReason::ExpectedCloseAngle)?;
        Ok(Self::Map {
            map,
            key,
            value,
            close,
        })
    }

    /// Parses an option type.
    fn parse_option(p: &mut Parser<'_, Kind>, depth: usize) -> Result<Self, ParseError> {
        let option: Span =
            expect_keyword(p, Self::OPTION_KEYWORD, ParseErrorReason::ExpectedTypeTag)?;
        expect(p, Kind::LAngle, ParseErrorReason::ExpectedOpenAngle)?;
        let base: Box<Self> = Box::new(Self::parse_depth(p, depth + 1)?);
        let close: Span = expect(p, Kind::RAngle, ParseErrorReason::ExpectedCloseAngle)?;
        Ok(Self::Option {
            option,
            base,
            close,
        })
    }

    /// Parses a fixed-point decimal type.
    fn parse_fixed(p: &mut Parser<'_, Kind>) -> Result<Self, ParseError> {
        let fixed: Span =
            expect_keyword(p, Self::FIXED_KEYWORD, ParseErrorReason::ExpectedTypeTag)?;
        expect(p, Kind::LAngle, ParseErrorReason::ExpectedOpenAngle)?;
        let precision: Span = expect(p, Kind::Digits, ParseErrorReason::ExpectedNumber)?;
        expect(p, Kind::Comma, ParseErrorReason::ExpectedComma)?;
        let scale: Span = expect(p, Kind::Digits, ParseErrorReason::ExpectedNumber)?;
        let close: Span = expect(p, Kind::RAngle, ParseErrorReason::ExpectedCloseAngle)?;
        Ok(Self::Fixed {
            fixed,
            precision,
            scale,
            close,
        })
    }
}
