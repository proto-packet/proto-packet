use crate::service::ServiceMember;
use crate::{SchemaFileValidator, ValidateError, ValidateMember};
use lex::lexer::Span;
use proto_packet_parse::{MemberTree, ServiceMemberTree, ServiceTree};
use proto_packet_tree::{CallName, Service, TreeError, TypeName};

impl ValidateMember for ServiceMemberTree {
    type TypeDec = Service;
    type Member = ServiceMember;

    fn new_type_dec(type_name: TypeName) -> Service {
        Service::new(type_name)
    }

    fn validate(
        &self,
        validator: &SchemaFileValidator<'_>,
    ) -> Result<ServiceMember, ValidateError> {
        match self {
            Self::Call(call) => Ok(ServiceMember::Call(validator.validate_service_call(call)?)),
            Self::SubService(sub_service) => Ok(ServiceMember::SubService(
                validator.validate_sub_service(sub_service)?,
            )),
        }
    }

    fn add_member(service: &mut Service, member: ServiceMember) -> Result<(), TreeError> {
        match member {
            ServiceMember::Call(call) => service.add_call(call),
            ServiceMember::SubService(sub_service) => service.add_sub_service(sub_service),
        }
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
        let name: Span = tree.members[index].member_name();
        match error {
            TreeError::ReservedName { .. } => validator.reserved_error(error, name, &tree.reserved),
            _ => validator.duplicate_error(
                error,
                name,
                tree.members[..index]
                    .iter()
                    .map(ServiceMemberTree::member_name),
            ),
        }
    }
}
