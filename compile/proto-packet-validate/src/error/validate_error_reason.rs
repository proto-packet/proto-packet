use proto_packet_tree::{ConfigName, FixedType, TreeError};
use std::fmt::{Display, Formatter};

/// The reason for a validate error.
#[must_use]
#[derive(Clone, Eq, PartialEq, Hash, Debug)]
pub enum ValidateErrorReason {
    /// A name breaks one of the naming rules.
    InvalidName {
        /// The rule the name breaks.
        message: &'static str,
    },

    /// No type has the name.
    UnknownType {
        /// The name.
        name: String,

        /// The built-in type name that is only a typo away from the name.
        suggestion: Option<&'static str>,
    },

    /// The length of an array is 0, too large, or not written as plain digits. (ex: `[01]u8`)
    InvalidArrayLength,

    /// A `fixed<P, S>` has a precision that isn't from 1 to 38, or a scale past its precision.
    InvalidFixed,

    /// A tag number is 0, too large, or not written as plain digits. (ex: `01`)
    InvalidTagNumber,

    /// A `box` is on a type that isn't a named type or an array. (ex: `box u8`)
    InvalidBox,

    /// A member of a service has no `returns`, and its type isn't a service. (ex: `ping: u8;`)
    InvalidSubService,

    /// No generator reads the config. (ex: `java.name` before Java is generated)
    UnknownConfig {
        /// The config name.
        config_name: ConfigName,
    },

    /// A config value isn't `true`, `false` or a string.
    ///
    /// # Note
    /// - A string can only escape a `"` or a `\`.
    InvalidConfigValue,

    /// A struct has a reserved statement.
    InvalidReserved,

    /// The tree rejects an element. (ex: a duplicate field name)
    Tree(TreeError),
}

impl ValidateErrorReason {
    //! Properties

    /// Gets the code.
    pub const fn code(&self) -> &'static str {
        match self {
            Self::InvalidName { .. } => "V_INVALID_NAME",
            Self::UnknownType { .. } => "V_UNKNOWN_TYPE",
            Self::InvalidArrayLength => "V_INVALID_ARRAY_LENGTH",
            Self::InvalidFixed => "V_INVALID_FIXED",
            Self::InvalidTagNumber => "V_INVALID_TAG_NUMBER",
            Self::InvalidBox => "V_INVALID_BOX",
            Self::InvalidSubService => "V_INVALID_SUB_SERVICE",
            Self::UnknownConfig { .. } => "V_UNKNOWN_CONFIG",
            Self::InvalidConfigValue => "V_INVALID_CONFIG_VALUE",
            Self::InvalidReserved => "V_INVALID_RESERVED",
            Self::Tree(error) => Self::tree_code(error),
        }
    }

    /// Gets the code of the tree `error`.
    const fn tree_code(error: &TreeError) -> &'static str {
        match error {
            TreeError::DuplicateFieldName { .. } => "V_DUPLICATE_FIELD_NAME",
            TreeError::DuplicateTagNumber { .. } => "V_DUPLICATE_TAG_NUMBER",
            TreeError::DuplicateCaseName { .. } => "V_DUPLICATE_CASE_NAME",
            TreeError::DuplicateCallName { .. } => "V_DUPLICATE_CALL_NAME",
            TreeError::DuplicateTypeName { .. } => "V_DUPLICATE_TYPE_NAME",
            TreeError::DuplicateImportName { .. } => "V_DUPLICATE_IMPORT_NAME",
            TreeError::ImportNameConflict { .. } => "V_IMPORT_NAME_CONFLICT",
            TreeError::DuplicateConfig { .. } => "V_DUPLICATE_CONFIG",
            TreeError::DuplicateModPath { .. } => "V_DUPLICATE_MOD_PATH",
            TreeError::DuplicateMount { .. } => "V_DUPLICATE_MOUNT",
            TreeError::MountConflict { .. } => "V_MOUNT_CONFLICT",
            TreeError::DuplicateReserved { .. } | TreeError::OverlappingReserved { .. } => {
                "V_DUPLICATE_RESERVED"
            }
            TreeError::InvalidReservedName { .. } => "V_INVALID_NAME",
            TreeError::InvalidTagRange { .. } => "V_INVALID_TAG_RANGE",
            TreeError::ReservedTagNumber { .. } => "V_RESERVED_TAG_NUMBER",
            TreeError::ReservedName { .. } => "V_RESERVED_NAME",
            TreeError::ReservedTagInService { .. } => "V_INVALID_RESERVED",
        }
    }
}

impl Display for ValidateErrorReason {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InvalidName { message } => f.write_str(message),
            Self::UnknownType { name, .. } => write!(f, "unknown type `{name}`"),
            Self::InvalidArrayLength => write!(
                f,
                "the length of an array is from 1 to {}, with no sign & no leading zero",
                u32::MAX
            ),
            Self::InvalidFixed => write!(
                f,
                "a `fixed<P, S>` has from 1 to {} digits `P` & from 0 to `P` digits `S` after the point, with no sign & no leading zero",
                FixedType::MAX_PRECISION
            ),
            Self::InvalidTagNumber => write!(
                f,
                "a tag number is from 1 to {}, with no sign & no leading zero",
                u16::MAX
            ),
            Self::InvalidBox => f.write_str("only a named type or an array can be a `box`"),
            Self::InvalidSubService => {
                f.write_str("a member of a service without `returns` must be a service")
            }
            Self::UnknownConfig { config_name } => write!(f, "unknown config `{config_name}`"),
            Self::InvalidConfigValue => f.write_str(
                "a config value is `true`, `false` or a string, with `\\\"` & `\\\\` escapes",
            ),
            Self::InvalidReserved => f.write_str(
                "a struct can't reserve anything, since its fields are found by their place",
            ),
            Self::Tree(error) => Display::fmt(error, f),
        }
    }
}
