use crate::{TagRange, TreeError, TypeName};
use std::num::NonZeroU16;

/// The tag numbers & the names that the members of a type can't use.
///
/// # Contract
/// - No two ranges share a tag number, & no two names are the same.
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
    pub fn is_empty(&self) -> bool {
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
        if self
            .tag_ranges
            .iter()
            .any(|other: &TagRange| other.overlaps(tag_range))
        {
            let item: String = tag_range.to_string();
            return Err(TreeError::DuplicateReserved { item });
        }
        self.tag_ranges.push(tag_range);
        Ok(())
    }
}

impl Reserved {
    //! Names

    /// Gets the names.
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
        if self.is_name_reserved(name.as_str()) {
            return Err(TreeError::DuplicateReserved { item: name });
        }
        self.names.push(name);
        Ok(())
    }
}

impl Reserved {
    //! Validation

    /// Checks if a member of the type with the `type_name` can use the `tag_number` & `name`.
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
