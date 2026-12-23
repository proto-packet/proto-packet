use crate::{
    Config, Reserved, ServiceCall, TreeError, TypeName, TypeNameRef, TypeTag, WithCallName,
    WithReserved, WithTypeName,
};

/// A service.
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
    pub(crate) is_deprecated: bool,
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
            is_deprecated: false,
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
        self.calls
            .iter()
            .find(|call: &&ServiceCall| call.call_name() == name)
    }

    /// Maps the type tags of the request and the response of each call with the `map` function.
    ///
    /// # Note
    /// - The `map` function gets the name of the service, the name of the call and a type tag.
    ///
    /// # Errors
    /// Returns the first error of the `map` function.
    pub fn try_map_type_tags<E, F>(&mut self, mut map: F) -> Result<(), E>
    where
        F: FnMut(TypeNameRef<'_>, &str, &TypeTag) -> Result<TypeTag, E>,
    {
        for call in &mut self.calls {
            let request: TypeTag = map(self.type_name.to_ref(), &call.call_name(), &call.request)?;
            let response: TypeTag =
                map(self.type_name.to_ref(), &call.call_name(), &call.response)?;
            call.request = request;
            call.response = response;
        }
        Ok(())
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
        if let Some(tag_range) = reserved.tag_ranges().first() {
            return Err(TreeError::ReservedTagInService {
                type_name: self.type_name.clone(),
                tag_range: *tag_range,
            });
        }
        for call in &self.calls {
            reserved.allows_name(&self.type_name, &call.call_name())?;
        }
        self.reserved = reserved;
        Ok(())
    }
}
