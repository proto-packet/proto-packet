use proto_packet_tree::{CallNameRef, Service, ServiceCall, SubService, WithCallName};

/// Gets the name the `call_name` fn makes from each call of the `service`, and the name the
/// `sub_service_name` fn makes from each sub-service.
///
/// # Note
/// - Each name comes with the name of the call or the sub-service in the schema.
/// - A client has a function for each of them, so no two can make the same name.
pub(crate) fn service_names<C, S>(
    service: &Service,
    call_name: C,
    sub_service_name: S,
) -> Vec<(CallNameRef<'_>, String)>
where
    C: Fn(&ServiceCall) -> String,
    S: Fn(&SubService) -> String,
{
    service
        .calls()
        .iter()
        .map(|call: &ServiceCall| (call.call_name(), call_name(call)))
        .chain(
            service
                .sub_services()
                .iter()
                .map(|sub_service: &SubService| {
                    (sub_service.call_name(), sub_service_name(sub_service))
                }),
        )
        .collect()
}
