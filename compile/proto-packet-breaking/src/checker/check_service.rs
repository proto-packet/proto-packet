use crate::{BreakingChange, BreakingChecker};
use proto_packet_tree::{QualifiedName, Service, ServiceCall, WithCallName};

impl BreakingChecker {
    //! Services

    /// Adds the breaking changes from the `old` service with the `name` to the `new` one.
    ///
    /// # Note
    /// - A call is found by its name, which a client calls it by.
    pub(crate) fn check_service(
        &self,
        name: &QualifiedName,
        old: &Service,
        new: &Service,
        changes: &mut Vec<BreakingChange>,
    ) {
        for call in old.calls() {
            match new.call_with_name(call.call_name().value()) {
                Some(new_call) if !self.is_same_call(call, new_call) => {
                    changes.push(BreakingChange::CallTypeChanged {
                        name: name.clone(),
                        call_name: call.call_name().into_owned(),
                    });
                }
                Some(_) => {}
                None => changes.push(BreakingChange::CallRemoved {
                    name: name.clone(),
                    call_name: call.call_name().into_owned(),
                }),
            }
        }
    }

    /// Checks if the `old` call and the `new` one have the same request and response types.
    fn is_same_call(&self, old: &ServiceCall, new: &ServiceCall) -> bool {
        old.request() == new.request() && old.response() == new.response()
    }
}
