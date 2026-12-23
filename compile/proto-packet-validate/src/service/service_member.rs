use proto_packet_tree::{ServiceCall, SubService};

/// A member of a service.
#[must_use]
#[derive(Clone, Eq, PartialEq, Debug)]
pub(crate) enum ServiceMember {
    /// A call.
    Call(ServiceCall),

    /// A sub-service.
    SubService(SubService),
}
