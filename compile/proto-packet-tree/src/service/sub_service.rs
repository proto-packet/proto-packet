use crate::{CallName, CallNameRef, Config, QualifiedName, WithCallName};

/// A service that is part of another service.
///
/// # Note
/// - It is named like a call, since the calls and the sub-services of a service share their names.
#[must_use]
#[derive(Clone, Eq, PartialEq, Hash, Debug)]
pub struct SubService {
    pub(crate) comments: Vec<String>,
    pub(crate) config: Config,
    pub(crate) is_deprecated: bool,
    call_name: CallName,
    pub(crate) service_name: QualifiedName,
}

impl SubService {
    //! Construction

    /// Creates a new [SubService].
    pub fn new(call_name: CallName, service_name: QualifiedName) -> Self {
        Self {
            comments: Vec::default(),
            config: Config::default(),
            is_deprecated: false,
            call_name,
            service_name,
        }
    }
}

impl SubService {
    //! Properties

    /// Gets the name of its service.
    #[must_use]
    pub const fn service_name(&self) -> &QualifiedName {
        &self.service_name
    }
}

impl WithCallName for SubService {
    fn call_name(&self) -> CallNameRef<'_> {
        self.call_name.to_ref()
    }
}
