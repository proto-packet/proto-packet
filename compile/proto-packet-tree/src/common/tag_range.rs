use crate::TreeError;
use std::fmt::{Display, Formatter};
use std::num::NonZeroU16;

/// An inclusive range of tag numbers.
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
    pub const fn new(start: NonZeroU16, end: NonZeroU16) -> Result<Self, TreeError> {
        if start.get() > end.get() {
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
    pub const fn start(self) -> NonZeroU16 {
        self.start
    }

    /// Gets the last tag number.
    #[must_use]
    pub const fn end(self) -> NonZeroU16 {
        self.end
    }

    /// Checks if the range contains the `tag_number`.
    #[must_use]
    pub const fn contains(self, tag_number: NonZeroU16) -> bool {
        let tag_number: u16 = tag_number.get();
        self.start.get() <= tag_number && tag_number <= self.end.get()
    }

    /// Checks if the range shares a tag number with the `other` range.
    #[must_use]
    pub const fn overlaps(self, other: Self) -> bool {
        self.start.get() <= other.end.get() && other.start.get() <= self.end.get()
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn const_construction_and_predicates() {
        const VALID: Result<TagRange, TreeError> =
            TagRange::new(NonZeroU16::new(2).unwrap(), NonZeroU16::new(5).unwrap());
        const INVALID: Result<TagRange, TreeError> =
            TagRange::new(NonZeroU16::new(5).unwrap(), NonZeroU16::new(2).unwrap());
        const RANGE: TagRange = TagRange {
            start: NonZeroU16::new(2).unwrap(),
            end: NonZeroU16::new(5).unwrap(),
        };
        const OTHER: TagRange = TagRange {
            start: NonZeroU16::new(5).unwrap(),
            end: NonZeroU16::new(7).unwrap(),
        };
        const DISJOINT: TagRange = TagRange {
            start: NonZeroU16::new(6).unwrap(),
            end: NonZeroU16::new(8).unwrap(),
        };
        const START: NonZeroU16 = RANGE.start();
        const END: NonZeroU16 = RANGE.end();
        const CONTAINS_THREE: bool = RANGE.contains(NonZeroU16::new(3).unwrap());
        const CONTAINS_SIX: bool = RANGE.contains(NonZeroU16::new(6).unwrap());
        const OVERLAPS_OTHER: bool = RANGE.overlaps(OTHER);
        const OVERLAPS_DISJOINT: bool = RANGE.overlaps(DISJOINT);

        const {
            assert!(START.get() == 2);
            assert!(END.get() == 5);
            assert!(CONTAINS_THREE);
            assert!(!CONTAINS_SIX);
            assert!(OVERLAPS_OTHER);
            assert!(!OVERLAPS_DISJOINT);
        }

        assert_eq!(VALID, Ok(RANGE));
        assert!(matches!(INVALID, Err(TreeError::InvalidTagRange { .. })));
    }

    #[test]
    fn boundaries_overlaps_and_display() {
        let tag = |value: u16| NonZeroU16::new(value).unwrap();

        let single: TagRange = TagRange::from(tag(5));
        assert_eq!(single, TagRange::new(tag(5), tag(5)).unwrap());
        assert_eq!(single.start(), tag(5));
        assert_eq!(single.end(), tag(5));
        assert!(!single.contains(tag(4)));
        assert!(single.contains(tag(5)));
        assert!(!single.contains(tag(6)));
        assert_eq!(single.to_string(), "5");

        let range: TagRange = TagRange::new(tag(2), tag(4)).unwrap();
        assert!(!range.contains(tag(1)));
        assert!(range.contains(tag(2)));
        assert!(range.contains(tag(3)));
        assert!(range.contains(tag(4)));
        assert!(!range.contains(tag(5)));
        assert_eq!(range.to_string(), "2 to 4");

        let adjacent: TagRange = TagRange::new(tag(5), tag(7)).unwrap();
        assert!(!range.overlaps(adjacent));
        assert!(!adjacent.overlaps(range));

        let touching: TagRange = TagRange::new(tag(4), tag(6)).unwrap();
        assert!(range.overlaps(touching));
        assert!(touching.overlaps(range));

        let inner: TagRange = TagRange::new(tag(3), tag(3)).unwrap();
        assert!(range.overlaps(inner));
        assert!(inner.overlaps(range));

        let invalid: TreeError = TagRange::new(tag(5), tag(4)).unwrap_err();
        assert_eq!(
            invalid,
            TreeError::InvalidTagRange {
                start: tag(5),
                end: tag(4),
            }
        );
    }
}
