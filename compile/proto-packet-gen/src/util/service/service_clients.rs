use crate::fixed_point_names;
use proto_packet_tree::{LinkedProject, QualifiedName, Service, SubService, TypeDec};
use std::collections::BTreeSet;

/// The services of a project that have a client.
///
/// # Note
/// - A service has a client when it or one of its sub-services has a call.
#[must_use]
#[derive(Clone, Debug, Default)]
pub(crate) struct ServiceClients {
    service_names: BTreeSet<QualifiedName>,
}

impl ServiceClients {
    //! Construction

    /// Creates a new [ServiceClients].
    pub(crate) fn new(project: &LinkedProject) -> Self {
        let service_names: BTreeSet<QualifiedName> = fixed_point_names(
            project,
            |found: &BTreeSet<QualifiedName>, type_dec: &TypeDec| match type_dec {
                TypeDec::Service(service) => {
                    !service.calls().is_empty()
                        || service
                            .sub_services()
                            .iter()
                            .any(|sub_service: &SubService| {
                                found.contains(sub_service.service_name())
                            })
                }
                TypeDec::Struct(_)
                | TypeDec::Message(_)
                | TypeDec::Enum(_)
                | TypeDec::Variant(_) => false,
            },
        );
        Self { service_names }
    }
}

impl ServiceClients {
    //! Properties

    /// Checks if the `service` has a client.
    pub(crate) fn has_client(&self, service: &Service) -> bool {
        !service.calls().is_empty() || !self.sub_services(service).is_empty()
    }

    /// Gets the sub-services of the `service` that have a client.
    pub(crate) fn sub_services<'a>(&self, service: &'a Service) -> Vec<&'a SubService> {
        service
            .sub_services()
            .iter()
            .filter(|sub_service: &&SubService| {
                self.service_names.contains(sub_service.service_name())
            })
            .collect()
    }
}
