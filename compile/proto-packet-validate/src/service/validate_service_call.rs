use crate::{SchemaFileValidator, ValidateError};
use proto_packet_parse::ServiceCallTree;
use proto_packet_tree::{CallName, ServiceCall, TypeTag, WithConfig, WithDeprecated};

impl SchemaFileValidator<'_> {
    //! Service Calls

    /// Validates a call of a service.
    pub fn validate_service_call(
        &self,
        tree: &ServiceCallTree,
    ) -> Result<ServiceCall, ValidateError> {
        let call_name: CallName = self.validate_name(tree.call_name)?;
        let request: TypeTag = self.validate_type_tag(&tree.request)?;
        let response: TypeTag = self.validate_type_tag(&tree.response)?;
        let mut call: ServiceCall = ServiceCall::new(call_name, request, response)
            .with_config(self.validate_config(&tree.config)?)
            .with_deprecated(tree.deprecated.is_some());
        self.add_comments(&mut call, &tree.comments);
        Ok(call)
    }
}
