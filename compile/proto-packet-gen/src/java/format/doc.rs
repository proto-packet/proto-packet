/// A piece of the layout of Java code, as google-java-format builds it.
///
/// # Note
/// - A level is put on one line when it fits, else its breaks are taken as their fill says.
pub(crate) enum Doc {
    /// Text that is never split.
    Token(String),

    /// A space that is never split.
    Space,

    /// A place the line may be split.
    Break(Break),

    /// A group of docs that is split as one.
    Level(Level),
}

/// How the breaks of a level that doesn't fit on one line are taken.
#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub(crate) enum Fill {
    /// Every break of the level is taken.
    Unified,

    /// A break is taken only when the code up to the next break doesn't fit.
    Independent,
}

/// The extra indent of a level or a break.
#[derive(Copy, Clone, Debug)]
pub(crate) enum Indent {
    /// A fixed indent.
    Fixed(usize),

    /// The first indent when the break with the tag was taken, else the second.
    If(usize, usize, usize),

    /// An indent that goes back by the amount.
    Back(usize),
}

/// A place the line may be split.
#[derive(Copy, Clone, Debug)]
pub(crate) struct Break {
    /// How the break is taken.
    pub(crate) fill: Fill,

    /// The text of the break when it isn't taken.
    pub(crate) flat: &'static str,

    /// The indent of the next line, past the indent of the level.
    pub(crate) indent: Indent,

    /// The tag that records if the break was taken.
    pub(crate) tag: Option<usize>,
}

/// A group of docs that is split as one.
pub(crate) struct Level {
    /// The indent of the level, past the indent of the level around it.
    pub(crate) indent: Indent,

    /// The docs.
    pub(crate) docs: Vec<Doc>,

    /// The width of the docs on one line.
    pub(crate) width: usize,
}

impl Doc {
    //! Properties

    /// Gets the width of the doc on one line.
    pub(crate) fn width(&self) -> usize {
        match self {
            Self::Token(text) => text.chars().count(),
            Self::Space => 1,
            Self::Break(brk) => brk.flat.len(),
            Self::Level(level) => level.width,
        }
    }

    /// Gets the width of the `docs` on one line.
    pub(crate) fn width_of(docs: &[Doc]) -> usize {
        docs.iter().map(Doc::width).sum()
    }
}

impl Indent {
    //! Properties

    /// Gets the indent with the `tags` that record which breaks were taken, past the `indent`.
    pub(crate) fn past(&self, indent: usize, tags: &[bool]) -> usize {
        match self {
            Self::Fixed(extra) => indent + extra,
            Self::If(tag, taken, not_taken) => {
                if tags[*tag] {
                    indent + taken
                } else {
                    indent + not_taken
                }
            }
            Self::Back(amount) => indent.saturating_sub(*amount),
        }
    }
}
