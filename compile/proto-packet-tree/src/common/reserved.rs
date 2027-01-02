use crate::naming::{validate_letter_start, validate_name};
use crate::{TagRange, TreeError, TypeName};
use std::num::NonZeroU16;

/// The tag numbers and the names that can't be used.
///
/// # Contract
/// - No two ranges share a tag number.
/// - No two names are the same.
#[must_use]
#[derive(Clone, Eq, PartialEq, Hash, Debug, Default)]
pub struct Reserved {
    tag_ranges: Vec<TagRange>,
    names: Vec<String>,
}

impl Reserved {
    //! Properties

    /// Checks if nothing is reserved.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.tag_ranges.is_empty() && self.names.is_empty()
    }
}

impl Reserved {
    //! Tag Numbers

    /// Gets the ranges of tag numbers.
    pub fn tag_ranges(&self) -> &[TagRange] {
        self.tag_ranges.as_slice()
    }

    /// Checks if the `tag_number` is reserved.
    #[must_use]
    pub fn is_tag_reserved(&self, tag_number: NonZeroU16) -> bool {
        self.tag_ranges
            .iter()
            .any(|tag_range: &TagRange| tag_range.contains(tag_number))
    }

    /// Adds the `tag_range`.
    pub fn add_tag_range(&mut self, tag_range: TagRange) -> Result<(), TreeError> {
        if let Some(existing) = self
            .tag_ranges
            .iter()
            .copied()
            .find(|other: &TagRange| other.overlaps(tag_range))
        {
            if existing.start() <= tag_range.start() && tag_range.end() <= existing.end() {
                let item: String = tag_range.to_string();
                return Err(TreeError::DuplicateReserved { item });
            }
            return Err(TreeError::OverlappingReserved {
                tag_range,
                existing,
            });
        }
        self.tag_ranges.push(tag_range);
        Ok(())
    }
}

impl Reserved {
    //! Names

    /// Gets the names.
    #[must_use]
    pub fn names(&self) -> &[String] {
        self.names.as_slice()
    }

    /// Checks if the `name` is reserved.
    #[must_use]
    pub fn is_name_reserved(&self, name: &str) -> bool {
        self.names.iter().any(|reserved: &String| reserved == name)
    }

    /// Adds the `name`.
    pub fn add_name(&mut self, name: String) -> Result<(), TreeError> {
        if let Err(message) =
            validate_name(name.as_str()).and_then(|()| validate_letter_start(name.as_str()))
        {
            return Err(TreeError::InvalidReservedName { name, message });
        }
        if self.is_name_reserved(name.as_str()) {
            return Err(TreeError::DuplicateReserved { item: name });
        }
        self.names.push(name);
        Ok(())
    }
}

impl Reserved {
    //! Validation

    /// Checks if a member of the type with the `type_name` can use the `tag_number` and `name`.
    pub fn allows_member(
        &self,
        type_name: &TypeName,
        tag_number: NonZeroU16,
        name: &str,
    ) -> Result<(), TreeError> {
        if self.is_tag_reserved(tag_number) {
            return Err(TreeError::ReservedTagNumber {
                type_name: type_name.clone(),
                tag_number,
            });
        }
        self.allows_name(type_name, name)
    }

    /// Checks if a member of the type with the `type_name` can use the `name`.
    pub fn allows_name(&self, type_name: &TypeName, name: &str) -> Result<(), TreeError> {
        if self.is_name_reserved(name) {
            return Err(TreeError::ReservedName {
                type_name: type_name.clone(),
                name: name.to_string(),
            });
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tag(value: u16) -> NonZeroU16 {
        NonZeroU16::new(value).unwrap()
    }

    #[test]
    fn add_name_validates_names() {
        let mut reserved: Reserved = Reserved::default();
        assert!(reserved.add_name("old_field".to_string()).is_ok());
        assert!(reserved.add_name("OldCase".to_string()).is_ok());
        assert!(matches!(
            reserved.add_name(String::new()),
            Err(TreeError::InvalidReservedName { .. })
        ));
        assert!(matches!(
            reserved.add_name("1invalid".to_string()),
            Err(TreeError::InvalidReservedName { .. })
        ));
        assert!(matches!(
            reserved.add_name("bad-name".to_string()),
            Err(TreeError::InvalidReservedName { .. })
        ));
        assert!(matches!(
            reserved.add_name("old_field".to_string()),
            Err(TreeError::DuplicateReserved { .. })
        ));
    }

    #[test]
    fn add_tag_range_distinguishes_duplicate_and_partial_overlap() {
        let mut reserved: Reserved = Reserved::default();
        let range: TagRange = TagRange::new(tag(2), tag(4)).unwrap();
        reserved.add_tag_range(range).unwrap();

        assert_eq!(
            reserved.add_tag_range(TagRange::from(tag(3))),
            Err(TreeError::DuplicateReserved {
                item: "3".to_string()
            })
        );
        let partial: TagRange = TagRange::new(tag(4), tag(6)).unwrap();
        let error: TreeError = reserved.add_tag_range(partial).unwrap_err();
        assert_eq!(
            error,
            TreeError::OverlappingReserved {
                tag_range: partial,
                existing: range,
            }
        );
        assert_eq!(error.to_string(), "`4 to 6` overlaps the reserved `2 to 4`");
    }

    #[test]
    fn queries_and_allows_checks() {
        let mut reserved: Reserved = Reserved::default();
        assert!(reserved.is_empty());
        assert!(reserved.tag_ranges().is_empty());
        assert!(reserved.names().is_empty());

        let first: TagRange = TagRange::new(tag(2), tag(4)).unwrap();
        let second: TagRange = TagRange::new(tag(5), tag(6)).unwrap();
        reserved.add_tag_range(first).unwrap();
        reserved.add_tag_range(second).unwrap();
        reserved.add_name("legacy".to_string()).unwrap();

        assert!(!reserved.is_empty());
        assert_eq!(reserved.tag_ranges(), &[first, second]);
        assert_eq!(reserved.names(), &["legacy".to_string()]);
        assert!(!reserved.is_tag_reserved(tag(1)));
        assert!(reserved.is_tag_reserved(tag(2)));
        assert!(reserved.is_tag_reserved(tag(5)));
        assert!(!reserved.is_tag_reserved(tag(7)));
        assert!(reserved.is_name_reserved("legacy"));
        assert!(!reserved.is_name_reserved("active"));

        let type_name: TypeName = TypeName::new("Note").unwrap();
        assert!(reserved.allows_member(&type_name, tag(1), "active").is_ok());
        assert_eq!(
            reserved.allows_member(&type_name, tag(3), "active"),
            Err(TreeError::ReservedTagNumber {
                type_name: type_name.clone(),
                tag_number: tag(3),
            })
        );
        assert_eq!(
            reserved.allows_member(&type_name, tag(1), "legacy"),
            Err(TreeError::ReservedName {
                type_name: type_name.clone(),
                name: "legacy".to_string(),
            })
        );
        assert!(reserved.allows_name(&type_name, "active").is_ok());
        assert_eq!(
            reserved.allows_name(&type_name, "legacy"),
            Err(TreeError::ReservedName {
                type_name,
                name: "legacy".to_string(),
            })
        );
    }
}
