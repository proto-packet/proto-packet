use crate::TreeError;
use std::fmt::{Display, Formatter};
use std::num::NonZeroU16;

/// A range of tag numbers, from its start to its end, with both.
///
/// # Contract
/// - The range starts at or before its end.
#[must_use]
#[derive(Copy, Clone, Ord, PartialOrd, Eq, PartialEq, Hash, Debug)]
pub struct TagRange {
    start: NonZeroU16,
    end: NonZeroU16,
}

impl TagRange {
    //! Construction

    /// Creates a new [TagRange].
    ///
    /// # Errors
    /// Returns an error if the range ends before it starts.
    pub fn new(start: NonZeroU16, end: NonZeroU16) -> Result<Self, TreeError> {
        if start > end {
            return Err(TreeError::InvalidTagRange { start, end });
        }
        Ok(Self { start, end })
    }
}

impl From<NonZeroU16> for TagRange {
    fn from(tag_number: NonZeroU16) -> Self {
        Self {
            start: tag_number,
            end: tag_number,
        }
    }
}

impl TagRange {
    //! Properties

    /// Gets the first tag number.
    #[must_use]
    pub const fn start(&self) -> NonZeroU16 {
        self.start
    }

    /// Gets the last tag number.
    #[must_use]
    pub const fn end(&self) -> NonZeroU16 {
        self.end
    }

    /// Checks if the range contains the `tag_number`.
    #[must_use]
    pub fn contains(&self, tag_number: NonZeroU16) -> bool {
        self.start <= tag_number && tag_number <= self.end
    }

    /// Checks if the range shares a tag number with the `other` range.
    #[must_use]
    pub fn overlaps(&self, other: Self) -> bool {
        self.start <= other.end && other.start <= self.end
    }
}

impl Display for TagRange {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        if self.start == self.end {
            write!(f, "{}", self.start)
        } else {
            write!(f, "{} to {}", self.start, self.end)
        }
    }
}
