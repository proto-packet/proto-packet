use proto_packet_tree::QualifiedName;
use std::collections::BTreeSet;

/// The deprecated types of a project, and the types whose code uses a deprecated element.
#[derive(Clone, Debug, Default)]
pub(crate) struct Deprecated {
    /// The deprecated types.
    pub(crate) types: BTreeSet<QualifiedName>,

    /// The types whose code uses a deprecated element.
    pub(crate) users: BTreeSet<QualifiedName>,
}
