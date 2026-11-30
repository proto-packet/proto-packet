use crate::{
    Config, Reserved, ServiceCall, TreeError, TypeName, TypeNameRef, TypeTag, WithCallName,
    WithReserved, WithTypeName,
};

/// A service, which is a set of calls.
///
/// # Contract
/// - No two calls have the same name.
/// - No call has a reserved name.
/// - No tag number is reserved, since a call has none.
#[must_use]
#[derive(Clone, Eq, PartialEq, Hash, Debug)]
pub struct Service {
    pub(crate) comments: Vec<String>,
    pub(crate) config: Config,
    reserved: Reserved,
    type_name: TypeName,
    calls: Vec<ServiceCall>,
}

impl Service {
    //! Construction

    /// Creates a new [Service].
    pub fn new(type_name: TypeName) -> Self {
        Self {
            comments: Vec::default(),
            config: Config::default(),
            reserved: Reserved::default(),
            type_name,
            calls: Vec::default(),
        }
    }
}

impl Service {
    //! Calls

    /// Gets the calls.
    pub fn calls(&self) -> &[ServiceCall] {
        self.calls.as_slice()
    }

    /// Gets the call with the `name`.
    pub fn call_with_name(&self, name: &str) -> Option<&ServiceCall> {
        self.calls.iter().find(|call| call.call_name() == name)
    }

    /// Gets the mutable type tags of the requests & the responses.
    pub fn type_tags_mut(&mut self) -> impl Iterator<Item = &mut TypeTag> {
        self.calls
            .iter_mut()
            .flat_map(|call: &mut ServiceCall| [&mut call.request, &mut call.response])
    }

    /// Adds the `call`.
    pub fn add_call(&mut self, call: ServiceCall) -> Result<(), TreeError> {
        if self.call_with_name(&call.call_name()).is_some() {
            return Err(TreeError::DuplicateCallName {
                type_name: self.type_name.clone(),
                call_name: call.call_name().into_owned(),
            });
        }
        self.reserved
            .allows_name(&self.type_name, &call.call_name())?;
        self.calls.push(call);
        Ok(())
    }
}

impl WithTypeName for Service {
    fn type_name(&self) -> TypeNameRef<'_> {
        self.type_name.to_ref()
    }
}

impl WithReserved for Service {
    fn reserved(&self) -> &Reserved {
        &self.reserved
    }

    fn set_reserved(&mut self, reserved: Reserved) -> Result<(), TreeError> {
        debug_assert!(reserved.tag_ranges().is_empty());

        for call in &self.calls {
            reserved.allows_name(&self.type_name, &call.call_name())?;
        }
        self.reserved = reserved;
        Ok(())
    }
}
