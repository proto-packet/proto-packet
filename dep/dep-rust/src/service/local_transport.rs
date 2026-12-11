use crate::service::{ClientError, Format, Service, ServiceError, ServiceErrorReason, Transport};

/// A transport that calls a service in this process, with the same context for every call.
///
/// # Note
/// - A call of another service is `NotFound`.
#[derive(Clone, Debug, Default)]
pub struct LocalTransport<S>
where
    S: Service,
{
    service: S,
    context: S::Context,
}

impl<S> LocalTransport<S>
where
    S: Service,
{
    //! Construction

    /// Creates a new [LocalTransport] of the `service` with the `context` of its calls.
    pub const fn new(service: S, context: S::Context) -> Self {
        Self { service, context }
    }
}

impl<S> Transport for LocalTransport<S>
where
    S: Service,
{
    async fn call(
        &self,
        service: &str,
        call: &str,
        request: Vec<u8>,
    ) -> Result<Vec<u8>, ClientError> {
        if service != S::NAME {
            return Err(ServiceError::from(ServiceErrorReason::NotFound).into());
        }
        Ok(self
            .service
            .handle(&self.context, call, Format::Binary, &request)
            .await?)
    }
}
