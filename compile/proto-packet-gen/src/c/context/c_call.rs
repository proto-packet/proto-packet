use crate::Docs;
use crate::c::CType;
use proto_packet_tree::CallNameRef;

/// A call of a service, with its names and its C types.
#[must_use]
#[derive(Clone, Debug)]
pub(crate) struct CCall<'a> {
    /// The name in the schema, which is also its name in a request.
    pub(crate) name: CallNameRef<'a>,

    /// The member of the C struct of the service, which is the function of the call.
    pub(crate) member: String,

    /// The C type of the request.
    pub(crate) request: CType,

    /// The C type of the response.
    pub(crate) response: CType,

    /// The docs.
    pub(crate) docs: Docs,
}
