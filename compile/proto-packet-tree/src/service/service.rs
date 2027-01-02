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
    #[must_use]
    pub fn call_with_name(&self, name: &str) -> Option<&ServiceCall> {
        self.calls
            .iter()
            .find(|call: &&ServiceCall| call.call_name() == name)
    }

    /// Adds the `call`.
    pub fn add_call(&mut self, call: ServiceCall) -> Result<(), TreeError> {
        self.can_add_name(call.call_name())?;
        self.calls.push(call);
        Ok(())
    }

    /// Maps the type tags of the request and the response of each call with the `map` function.
    ///
    /// # Note
    /// - The `map` function gets the name of the service, the name of the call and a type tag.
    ///
    /// # Errors
    /// Returns the first error of the `map` function. The type tags before it stay mapped.
    pub(crate) fn try_map_type_tags<E, F>(&mut self, mut map: F) -> Result<(), E>
    where
        F: FnMut(TypeNameRef<'_>, &str, &TypeTag) -> Result<TypeTag, E>,
    {
        for call in &mut self.calls {
            call.request = map(self.type_name.to_ref(), &call.call_name(), &call.request)?;
            call.response = map(self.type_name.to_ref(), &call.call_name(), &call.response)?;
        }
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
    #[must_use]
    pub fn sub_service_with_name(&self, name: &str) -> Option<&SubService> {
        self.sub_services
            .iter()
            .find(|sub_service: &&SubService| sub_service.call_name() == name)
    }

    /// Adds the `sub_service`.
    pub fn add_sub_service(&mut self, sub_service: SubService) -> Result<(), TreeError> {
        self.can_add_name(sub_service.call_name())?;
        self.sub_services.push(sub_service);
        Ok(())
    }

    /// Maps the name of the service of each sub-service with the `map` function.
    ///
    /// # Note
    /// - The `map` function gets the name of the service, the name of the sub-service and the name
    ///   of its service.
    ///
    /// # Errors
    /// Returns the first error of the `map` function. The names before it stay mapped.
    pub(crate) fn try_map_sub_services<E, F>(&mut self, mut map: F) -> Result<(), E>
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
}

impl Service {
    //! Names

    /// Gets the name of each call followed by each sub-service.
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{GeneralType, TagRange, call_name, qualified_name, tag, type_name};

    #[test]
    fn rejects_duplicate_and_reserved_names() {
        let mut service: Service = Service::new(type_name("Api"));
        let mut reserved: Reserved = Reserved::default();
        reserved
            .add_name("legacy".to_string())
            .expect("the name is new");
        service
            .set_reserved(reserved.clone())
            .expect("no member is reserved");

        let ping: ServiceCall = ServiceCall::new(
            call_name("ping"),
            TypeTag::from(GeneralType::Boolean),
            TypeTag::from(GeneralType::String),
        );
        let admin: SubService = SubService::new(call_name("admin"), qualified_name("ops.Admin"));
        service.add_call(ping.clone()).expect("the call is new");
        service
            .add_sub_service(admin.clone())
            .expect("the sub-service is new");

        assert_eq!(service.calls(), std::slice::from_ref(&ping));
        assert_eq!(service.call_with_name("ping"), Some(&ping));
        assert_eq!(service.call_with_name("admin"), None);
        assert_eq!(service.sub_services(), std::slice::from_ref(&admin));
        assert_eq!(service.sub_service_with_name("admin"), Some(&admin));
        assert_eq!(service.sub_service_with_name("ping"), None);

        assert!(matches!(
            service.add_call(ServiceCall::new(
                call_name("ping"),
                TypeTag::from(GeneralType::Boolean),
                TypeTag::from(GeneralType::Boolean),
            )),
            Err(TreeError::DuplicateCallName { .. })
        ));
        assert!(matches!(
            service.add_call(ServiceCall::new(
                call_name("admin"),
                TypeTag::from(GeneralType::Boolean),
                TypeTag::from(GeneralType::Boolean),
            )),
            Err(TreeError::DuplicateCallName { .. })
        ));
        assert!(matches!(
            service.add_sub_service(SubService::new(
                call_name("ping"),
                qualified_name("ops.Other"),
            )),
            Err(TreeError::DuplicateCallName { .. })
        ));
        assert!(matches!(
            service.add_sub_service(SubService::new(
                call_name("admin"),
                qualified_name("ops.Other"),
            )),
            Err(TreeError::DuplicateCallName { .. })
        ));
        assert!(matches!(
            service.add_call(ServiceCall::new(
                call_name("legacy"),
                TypeTag::from(GeneralType::Boolean),
                TypeTag::from(GeneralType::Boolean),
            )),
            Err(TreeError::ReservedName { .. })
        ));
        assert!(matches!(
            service.add_sub_service(SubService::new(
                call_name("legacy"),
                qualified_name("ops.Legacy"),
            )),
            Err(TreeError::ReservedName { .. })
        ));

        let mut with_tag: Reserved = Reserved::default();
        with_tag
            .add_tag_range(TagRange::from(tag(1)))
            .expect("the tags are new");
        assert!(matches!(
            service.set_reserved(with_tag),
            Err(TreeError::ReservedTagInService { .. })
        ));
        assert_eq!(service.reserved(), &reserved);

        let mut conflicting_call: Reserved = Reserved::default();
        conflicting_call
            .add_name("ping".to_string())
            .expect("the name is new");
        assert!(matches!(
            service.set_reserved(conflicting_call),
            Err(TreeError::ReservedName { .. })
        ));
        assert_eq!(service.reserved(), &reserved);

        let mut conflicting_sub: Reserved = Reserved::default();
        conflicting_sub
            .add_name("admin".to_string())
            .expect("the name is new");
        assert!(matches!(
            service.set_reserved(conflicting_sub),
            Err(TreeError::ReservedName { .. })
        ));
        assert_eq!(service.reserved(), &reserved);
    }
}
