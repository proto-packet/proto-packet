use crate::{SchemaFileValidator, ValidateError};
use lex::lexer::Span;
use proto_packet_parse::{ServiceCallTree, ServiceTree};
use proto_packet_tree::{CallName, Config, Service, ServiceCall, TreeError};

impl SchemaFileValidator<'_> {
    //! Services

    /// Validates a service.
    ///
    /// # Note
    /// - The errors of every part & every call are returned.
    pub fn validate_service(&self, tree: &ServiceTree) -> Result<Service, Vec<ValidateError>> {
        let mut errors: Vec<ValidateError> = Vec::default();
        let mut service: Option<Service> =
            self.validate_new_type(tree.type_name, Service::new, &mut errors);
        let config: Config = self.validate_type_config(&tree.config, &mut errors);
        self.validate_type_reserved::<CallName, Service>(
            service.as_mut(),
            tree.type_name,
            &tree.reserved,
            &mut errors,
        );
        self.add_service_calls(tree, service.as_mut(), &mut errors);
        self.finish_type(service, config, &tree.comments, errors)
    }

    /// Validates the calls of the service `tree` & adds them to the `service`.
    fn add_service_calls(
        &self,
        tree: &ServiceTree,
        mut service: Option<&mut Service>,
        errors: &mut Vec<ValidateError>,
    ) {
        for (index, call_tree) in tree.members.iter().enumerate() {
            let call: ServiceCall = match self.validate_service_call(call_tree) {
                Ok(call) => call,
                Err(error) => {
                    errors.push(error);
                    continue;
                }
            };
            if let Some(service) = service.as_deref_mut()
                && let Err(error) = service.add_call(call)
            {
                errors.push(self.call_error(error, tree, index));
            }
        }
    }

    /// Creates the error of the tree `error` of the call at the `index` of the service `tree`.
    ///
    /// # Note
    /// - The error also points at the earlier call or the reserved name it conflicts with.
    fn call_error(&self, error: TreeError, tree: &ServiceTree, index: usize) -> ValidateError {
        let call_name: Span = tree.members[index].call_name;
        match error {
            TreeError::ReservedName { .. } => self.reserved_error(error, call_name, &tree.reserved),
            _ => self.duplicate_error(
                error,
                call_name,
                tree.members[..index]
                    .iter()
                    .map(|earlier: &ServiceCallTree| earlier.call_name),
            ),
        }
    }
}
