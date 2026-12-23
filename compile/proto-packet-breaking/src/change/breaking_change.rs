use proto_packet_tree::{CallName, CaseName, FieldName, QualifiedName, TagRange};
use std::fmt::{Display, Formatter};
use std::num::NonZeroU16;

/// A change from one version of a project to the next that breaks the data of the old version.
#[must_use]
#[derive(Clone, Eq, PartialEq, Hash, Debug)]
pub enum BreakingChange {
    /// A type is removed.
    TypeRemoved {
        /// The name of the type.
        name: QualifiedName,
    },

    /// A type is a different kind of type. (ex: a struct that is now a message)
    TypeKindChanged {
        /// The name of the type.
        name: QualifiedName,

        /// The keyword of the old kind.
        old: &'static str,

        /// The keyword of the new kind.
        new: &'static str,
    },

    /// A struct has different fields, which changes its layout.
    StructChanged {
        /// The name of the struct.
        name: QualifiedName,
    },

    /// A message field is removed without reserving its tag number.
    TagNotReserved {
        /// The name of the message.
        name: QualifiedName,

        /// The name of the field.
        field_name: FieldName,

        /// The tag number.
        tag_number: NonZeroU16,
    },

    /// A message field has a different type for its tag number.
    FieldTypeChanged {
        /// The name of the message.
        name: QualifiedName,

        /// The name of the field now.
        field_name: FieldName,

        /// The tag number.
        tag_number: NonZeroU16,
    },

    /// A message field has a different tag number.
    FieldTagChanged {
        /// The name of the message.
        name: QualifiedName,

        /// The name of the field.
        field_name: FieldName,

        /// The old tag number.
        old: NonZeroU16,

        /// The new tag number.
        new: NonZeroU16,
    },

    /// A struct or a message field has a different name.
    FieldRenamed {
        /// The name of the struct or the message.
        name: QualifiedName,

        /// The old name of the field.
        old: FieldName,

        /// The new name of the field.
        new: FieldName,
    },

    /// A tag number range of a type isn't reserved anymore.
    ReservedTagRemoved {
        /// The name of the type.
        name: QualifiedName,

        /// The tag number range.
        tag_range: TagRange,
    },

    /// A name of a type isn't reserved anymore.
    ReservedNameRemoved {
        /// The name of the type.
        name: QualifiedName,

        /// The reserved name.
        reserved_name: String,
    },

    /// An enum or a variant case is removed.
    CaseRemoved {
        /// The name of the enum or the variant.
        name: QualifiedName,

        /// The name of the case.
        case_name: CaseName,

        /// The tag number.
        tag_number: NonZeroU16,
    },

    /// An enum case has a different tag number.
    CaseTagChanged {
        /// The name of the enum.
        name: QualifiedName,

        /// The name of the case.
        case_name: CaseName,

        /// The old tag number.
        old: NonZeroU16,

        /// The new tag number.
        new: NonZeroU16,
    },

    /// An enum or a variant case has a different name.
    CaseRenamed {
        /// The name of the enum or the variant.
        name: QualifiedName,

        /// The old name of the case.
        old: CaseName,

        /// The new name of the case.
        new: CaseName,
    },

    /// A variant case has a different type for its tag number.
    ///
    /// # Note
    /// - A case that gains or loses its value has a different type.
    CaseTypeChanged {
        /// The name of the variant.
        name: QualifiedName,

        /// The name of the case now.
        case_name: CaseName,

        /// The tag number.
        tag_number: NonZeroU16,
    },

    /// A call of a service is removed.
    CallRemoved {
        /// The name of the service.
        name: QualifiedName,

        /// The name of the call.
        call_name: CallName,
    },

    /// A call of a service has a different request or response type.
    CallTypeChanged {
        /// The name of the service.
        name: QualifiedName,

        /// The name of the call.
        call_name: CallName,
    },

    /// A sub-service of a service is removed.
    SubServiceRemoved {
        /// The name of the service.
        name: QualifiedName,

        /// The name of the sub-service.
        call_name: CallName,
    },

    /// A sub-service of a service is a different service.
    SubServiceChanged {
        /// The name of the service.
        name: QualifiedName,

        /// The name of the sub-service.
        call_name: CallName,
    },
}

impl BreakingChange {
    //! Properties

    /// Gets the code.
    pub const fn code(&self) -> &'static str {
        match self {
            Self::TypeRemoved { .. } => "B_TYPE_REMOVED",
            Self::TypeKindChanged { .. } => "B_TYPE_KIND_CHANGED",
            Self::StructChanged { .. } => "B_STRUCT_CHANGED",
            Self::TagNotReserved { .. } => "B_TAG_NOT_RESERVED",
            Self::FieldTypeChanged { .. } => "B_FIELD_TYPE_CHANGED",
            Self::FieldTagChanged { .. } => "B_FIELD_TAG_CHANGED",
            Self::FieldRenamed { .. } => "B_FIELD_RENAMED",
            Self::ReservedTagRemoved { .. } | Self::ReservedNameRemoved { .. } => {
                "B_RESERVED_REMOVED"
            }
            Self::CaseRemoved { .. } => "B_CASE_REMOVED",
            Self::CaseTagChanged { .. } => "B_CASE_TAG_CHANGED",
            Self::CaseRenamed { .. } => "B_CASE_RENAMED",
            Self::CaseTypeChanged { .. } => "B_CASE_TYPE_CHANGED",
            Self::CallRemoved { .. } => "B_CALL_REMOVED",
            Self::CallTypeChanged { .. } => "B_CALL_TYPE_CHANGED",
            Self::SubServiceRemoved { .. } => "B_SUB_SERVICE_REMOVED",
            Self::SubServiceChanged { .. } => "B_SUB_SERVICE_CHANGED",
        }
    }

    /// Gets the name of the type with the change.
    pub const fn name(&self) -> &QualifiedName {
        match self {
            Self::TypeRemoved { name }
            | Self::TypeKindChanged { name, .. }
            | Self::StructChanged { name }
            | Self::TagNotReserved { name, .. }
            | Self::FieldTypeChanged { name, .. }
            | Self::FieldTagChanged { name, .. }
            | Self::FieldRenamed { name, .. }
            | Self::ReservedTagRemoved { name, .. }
            | Self::ReservedNameRemoved { name, .. }
            | Self::CaseRemoved { name, .. }
            | Self::CaseTagChanged { name, .. }
            | Self::CaseRenamed { name, .. }
            | Self::CaseTypeChanged { name, .. }
            | Self::CallRemoved { name, .. }
            | Self::CallTypeChanged { name, .. }
            | Self::SubServiceRemoved { name, .. }
            | Self::SubServiceChanged { name, .. } => name,
        }
    }
}

impl Display for BreakingChange {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::TypeRemoved { name } => write!(f, "the type `{name}` was removed"),
            Self::TypeKindChanged { name, old, new } => {
                write!(f, "the {old} `{name}` is now a {new}")
            }
            Self::StructChanged { name } => {
                write!(
                    f,
                    "the fields of the struct `{name}` changed, so its layout changed"
                )
            }
            Self::TagNotReserved {
                name,
                field_name,
                tag_number,
            } => write!(
                f,
                "the field `{name}.{field_name}` was removed without reserving its tag number {tag_number}"
            ),
            Self::FieldTypeChanged {
                name, field_name, ..
            } => write!(f, "the field `{name}.{field_name}` has a different type"),
            Self::FieldTagChanged {
                name,
                field_name,
                old,
                new,
            } => write!(
                f,
                "the tag number of the field `{name}.{field_name}` changed from {old} to {new}"
            ),
            Self::FieldRenamed { name, old, new } => {
                write!(f, "the field `{name}.{old}` is now named `{new}`")
            }
            Self::ReservedTagRemoved { name, tag_range } => {
                write!(f, "`{tag_range}` isn't reserved in `{name}` anymore")
            }
            Self::ReservedNameRemoved {
                name,
                reserved_name,
            } => write!(f, "`{reserved_name}` isn't reserved in `{name}` anymore"),
            Self::CaseRemoved {
                name, case_name, ..
            } => write!(f, "the case `{name}.{case_name}` was removed"),
            Self::CaseTagChanged {
                name,
                case_name,
                old,
                new,
            } => write!(
                f,
                "the tag number of the case `{name}.{case_name}` changed from {old} to {new}"
            ),
            Self::CaseRenamed { name, old, new } => {
                write!(f, "the case `{name}.{old}` is now named `{new}`")
            }
            Self::CaseTypeChanged {
                name, case_name, ..
            } => write!(f, "the case `{name}.{case_name}` has a different type"),
            Self::CallRemoved { name, call_name } => {
                write!(f, "the call `{name}.{call_name}` was removed")
            }
            Self::CallTypeChanged { name, call_name } => write!(
                f,
                "the call `{name}.{call_name}` has a different request or response type"
            ),
            Self::SubServiceRemoved { name, call_name } => {
                write!(f, "the sub-service `{name}.{call_name}` was removed")
            }
            Self::SubServiceChanged { name, call_name } => {
                write!(
                    f,
                    "the sub-service `{name}.{call_name}` is a different service"
                )
            }
        }
    }
}
