use crate::{CallName, CaseName, ConfigName, FieldName, ModName, ModPath, TagRange, TypeName};
use std::fmt::{Display, Formatter};
use std::num::NonZeroU16;

/// An error building a schema tree.
#[must_use]
#[derive(Clone, Eq, PartialEq, Hash, Debug)]
pub enum TreeError {
    /// There was a duplicate field name.
    DuplicateFieldName {
        /// The name of the type.
        type_name: TypeName,

        /// The name of the field.
        field_name: FieldName,
    },

    /// There was a duplicate tag number.
    DuplicateTagNumber {
        /// The name of the type.
        type_name: TypeName,

        /// The tag number.
        tag_number: NonZeroU16,
    },

    /// There was a duplicate case name.
    DuplicateCaseName {
        /// The name of the type.
        type_name: TypeName,

        /// The name of the case.
        case_name: CaseName,
    },

    /// There was a duplicate name of a call or a sub-service.
    DuplicateCallName {
        /// The name of the service.
        type_name: TypeName,

        /// The name of the call or the sub-service.
        call_name: CallName,
    },

    /// There was a duplicate type name.
    DuplicateTypeName {
        /// The name of the type.
        type_name: TypeName,
    },

    /// There was a duplicate import name.
    DuplicateImportName {
        /// The type name of the import.
        type_name: TypeName,
    },

    /// An import name conflicted with a type name.
    ImportNameConflict {
        /// The type name.
        type_name: TypeName,
    },

    /// There was a duplicate config name.
    DuplicateConfig {
        /// The config name.
        config_name: ConfigName,
    },

    /// There was a duplicate mod path.
    DuplicateModPath {
        /// The mod path.
        mod_path: ModPath,
    },

    /// Two dependencies were mounted on the same mod.
    DuplicateMount {
        /// The mod.
        mount: ModName,
    },

    /// A dependency was mounted on a mod of the project.
    MountConflict {
        /// The mod.
        mount: ModName,

        /// The mod path of a schema file in the mod.
        mod_path: ModPath,
    },

    /// A tag number or a name was reserved twice.
    DuplicateReserved {
        /// The text of the item. (ex: `7 to 9`)
        item: String,
    },

    /// A reserved tag range overlapped an earlier reserved range.
    OverlappingReserved {
        /// The overlapping range.
        tag_range: TagRange,

        /// The earlier reserved range.
        existing: TagRange,
    },

    /// A reserved name broke a naming rule.
    InvalidReservedName {
        /// The invalid name.
        name: String,

        /// The rule the name broke.
        message: &'static str,
    },

    /// A range of tag numbers ended before it started.
    InvalidTagRange {
        /// The first tag number.
        start: NonZeroU16,

        /// The last tag number.
        end: NonZeroU16,
    },

    /// A member had a reserved tag number.
    ReservedTagNumber {
        /// The name of the type.
        type_name: TypeName,

        /// The tag number.
        tag_number: NonZeroU16,
    },

    /// A member had a reserved name.
    ReservedName {
        /// The name of the type.
        type_name: TypeName,

        /// The name.
        name: String,
    },

    /// A service reserved tag numbers.
    ReservedTagInService {
        /// The name of the service.
        type_name: TypeName,

        /// The reserved tag numbers.
        tag_range: TagRange,
    },
}

impl std::error::Error for TreeError {}

impl Display for TreeError {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::DuplicateFieldName {
                type_name,
                field_name,
            } => write!(f, "duplicate field name `{field_name}` in `{type_name}`"),
            Self::DuplicateTagNumber {
                type_name,
                tag_number,
            } => write!(f, "duplicate tag number `{tag_number}` in `{type_name}`"),
            Self::DuplicateCaseName {
                type_name,
                case_name,
            } => write!(f, "duplicate case name `{case_name}` in `{type_name}`"),
            Self::DuplicateCallName {
                type_name,
                call_name,
            } => write!(f, "duplicate call name `{call_name}` in `{type_name}`"),
            Self::DuplicateTypeName { type_name } => {
                write!(f, "duplicate type name `{type_name}`")
            }
            Self::DuplicateImportName { type_name } => {
                write!(f, "duplicate import name `{type_name}`")
            }
            Self::ImportNameConflict { type_name } => {
                write!(f, "the name `{type_name}` is imported and declared")
            }
            Self::DuplicateConfig { config_name } => {
                write!(f, "duplicate config `{config_name}`")
            }
            Self::DuplicateModPath { mod_path } => {
                write!(f, "duplicate mod path `{mod_path}`")
            }
            Self::DuplicateMount { mount } => {
                write!(f, "two dependencies have the mod `{mount}`")
            }
            Self::MountConflict { mount, mod_path } => write!(
                f,
                "the mod `{mount}` is a dependency, but the project has the schema file `{mod_path}`"
            ),
            Self::DuplicateReserved { item } => write!(f, "`{item}` is already reserved"),
            Self::OverlappingReserved {
                tag_range,
                existing,
            } => write!(f, "`{tag_range}` overlaps the reserved `{existing}`"),
            Self::InvalidReservedName { name, message } => {
                write!(f, "invalid reserved name `{name}` ({message})")
            }
            Self::InvalidTagRange { start, end } => {
                write!(f, "the tag range `{start} to {end}` ends before it starts")
            }
            Self::ReservedTagNumber {
                type_name,
                tag_number,
            } => write!(
                f,
                "the tag number `{tag_number}` is reserved in `{type_name}`"
            ),
            Self::ReservedName { type_name, name } => {
                write!(f, "the name `{name}` is reserved in `{type_name}`")
            }
            Self::ReservedTagInService {
                type_name,
                tag_range,
            } => write!(
                f,
                "the service `{type_name}` reserves `{tag_range}`, but its calls have no tag numbers"
            ),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{tag, type_name};

    #[test]
    fn displays_what_is_wrong() {
        let conflict: TreeError = TreeError::ImportNameConflict {
            type_name: type_name("Amount"),
        };
        let overlap: TreeError = TreeError::OverlappingReserved {
            tag_range: TagRange::new(tag(4), tag(6)).expect("the range is valid"),
            existing: TagRange::new(tag(2), tag(4)).expect("the range is valid"),
        };
        let test_cases: [(TreeError, &str); 2] = [
            (conflict, "the name `Amount` is imported and declared"),
            (overlap, "`4 to 6` overlaps the reserved `2 to 4`"),
        ];
        for (error, expected) in test_cases {
            assert_eq!(error.to_string(), expected, "{error:?}");
        }
    }
}
