use crate::{
    CallNameRef, Config, QualifiedName, Reserved, ServiceCall, SubService, TreeError, TypeName,
    TypeNameRef, TypeTag, WithCallName, WithReserved, WithTypeName,
};

/// A service.
///
/// # Contract
/// - No two calls or sub-services have the same name.
/// - No call or sub-service has a reserved name.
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
    sub_services: Vec<SubService>,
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
            sub_services: Vec::default(),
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
        self.can_add_name(call.call_name())?;
        self.calls.push(call);
        Ok(())
    }
}

impl Service {
    //! Sub-Services

    /// Gets the sub-services.
    pub fn sub_services(&self) -> &[SubService] {
        self.sub_services.as_slice()
    }

    /// Gets the sub-service with the `name`.
    pub fn sub_service_with_name(&self, name: &str) -> Option<&SubService> {
        self.sub_services
            .iter()
            .find(|sub_service: &&SubService| sub_service.call_name() == name)
    }

    /// Maps the name of the service of each sub-service with the `map` function.
    ///
    /// # Note
    /// - The `map` function gets the name of the service, the name of the sub-service and the name
    ///   of its service.
    ///
    /// # Errors
    /// Returns the first error of the `map` function.
    pub fn try_map_sub_services<E, F>(&mut self, mut map: F) -> Result<(), E>
    where
        F: FnMut(TypeNameRef<'_>, &str, &QualifiedName) -> Result<QualifiedName, E>,
    {
        for sub_service in &mut self.sub_services {
            sub_service.service_name = map(
                self.type_name.to_ref(),
                &sub_service.call_name(),
                &sub_service.service_name,
            )?;
        }
        Ok(())
    }

    /// Adds the `sub_service`.
    pub fn add_sub_service(&mut self, sub_service: SubService) -> Result<(), TreeError> {
        self.can_add_name(sub_service.call_name())?;
        self.sub_services.push(sub_service);
        Ok(())
    }
}

impl Service {
    //! Names

    /// Gets the name of each call, and then of each sub-service.
    fn names(&self) -> impl Iterator<Item = CallNameRef<'_>> {
        self.calls
            .iter()
            .map(ServiceCall::call_name)
            .chain(self.sub_services.iter().map(SubService::call_name))
    }

    /// Checks if a call or a sub-service with the `name` can be added.
    fn can_add_name(&self, name: CallNameRef<'_>) -> Result<(), TreeError> {
        if self.names().any(|other: CallNameRef<'_>| other == name) {
            return Err(TreeError::DuplicateCallName {
                type_name: self.type_name.clone(),
                call_name: name.into_owned(),
            });
        }
        self.reserved.allows_name(&self.type_name, &name)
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
        for name in self.names() {
            reserved.allows_name(&self.type_name, &name)?;
        }
        self.reserved = reserved;
        Ok(())
    }
}
