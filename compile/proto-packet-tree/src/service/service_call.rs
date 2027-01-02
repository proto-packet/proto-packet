use crate::{CallName, CallNameRef, Config, TypeTag, WithCallName};

/// A call of a service.
#[must_use]
#[derive(Clone, Eq, PartialEq, Hash, Debug)]
pub struct ServiceCall {
    pub(crate) comments: Vec<String>,
    pub(crate) config: Config,
    pub(crate) is_deprecated: bool,
    call_name: CallName,
    pub(crate) request: TypeTag,
    pub(crate) response: TypeTag,
}

impl ServiceCall {
    //! Construction

    /// Creates a new [ServiceCall].
    pub fn new(call_name: CallName, request: TypeTag, response: TypeTag) -> Self {
        Self {
            comments: Vec::default(),
            config: Config::default(),
            is_deprecated: false,
            call_name,
            request,
            response,
        }
    }
}

impl ServiceCall {
    //! Type Tags

    /// Gets the type tag of the request.
    pub const fn request(&self) -> &TypeTag {
        &self.request
    }

    /// Gets the type tag of the response.
    pub const fn response(&self) -> &TypeTag {
        &self.response
    }
}

impl WithCallName for ServiceCall {
    fn call_name(&self) -> CallNameRef<'_> {
        self.call_name.to_ref()
    }
}
