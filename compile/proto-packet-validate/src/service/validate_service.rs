use crate::{SchemaFileValidator, ValidateError, ValidateMember};
use lex::lexer::Span;
use proto_packet_parse::{ServiceCallTree, ServiceTree};
use proto_packet_tree::{CallName, Service, ServiceCall, TreeError, TypeName};

impl ValidateMember for ServiceCallTree {
    type TypeDec = Service;
    type Member = ServiceCall;

    fn new_type_dec(type_name: TypeName) -> Service {
        Service::new(type_name)
    }

    fn validate(&self, validator: &SchemaFileValidator<'_>) -> Result<ServiceCall, ValidateError> {
        validator.validate_service_call(self)
    }

    fn add_member(service: &mut Service, call: ServiceCall) -> Result<(), TreeError> {
        service.add_call(call)
    }

    fn validate_reserved(
        validator: &SchemaFileValidator<'_>,
        service: Option<&mut Service>,
        tree: &ServiceTree,
        errors: &mut Vec<ValidateError>,
    ) {
        validator.validate_type_reserved::<CallName, Service>(
            service,
            tree.type_name,
            &tree.reserved,
            errors,
        );
    }

    fn member_error(
        validator: &SchemaFileValidator<'_>,
        error: TreeError,
        tree: &ServiceTree,
        index: usize,
    ) -> ValidateError {
        let call_name: Span = tree.members[index].call_name;
        match error {
            TreeError::ReservedName { .. } => {
                validator.reserved_error(error, call_name, &tree.reserved)
            }
            _ => validator.duplicate_error(
                error,
                call_name,
                tree.members[..index]
                    .iter()
                    .map(|earlier: &ServiceCallTree| earlier.call_name),
            ),
        }
    }
}
