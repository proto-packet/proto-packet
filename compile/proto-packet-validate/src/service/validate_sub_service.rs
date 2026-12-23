use crate::{SchemaFileValidator, ValidateError, ValidateErrorReason};
use proto_packet_parse::SubServiceTree;
use proto_packet_tree::{CallName, SubService, TypeTag, WithConfig, WithDeprecated};

impl SchemaFileValidator<'_> {
    //! Sub-Services

    /// Validates a sub-service of a service.
    ///
    /// # Note
    /// - A built-in type isn't a service, so the member is a call without its `returns`.
    pub fn validate_sub_service(&self, tree: &SubServiceTree) -> Result<SubService, ValidateError> {
        let call_name: CallName = self.validate_name(tree.call_name)?;
        let TypeTag::Named(service_name) = self.validate_type_tag(&tree.service)? else {
            return Err(ValidateError::new(
                tree.service.span(),
                ValidateErrorReason::InvalidSubService,
            ));
        };
        let mut sub_service: SubService = SubService::new(call_name, service_name)
            .with_config(self.validate_config(&tree.config)?)
            .with_deprecated(tree.deprecated.is_some());
        self.add_comments(&mut sub_service, &tree.comments);
        Ok(sub_service)
    }
}
