use crate::service::{ClientError, Format, Service, ServiceError, ServiceErrorReason, Transport};
use alloc::vec::Vec;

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
    format: Format,
}

impl<S> LocalTransport<S>
where
    S: Service,
{
    //! Construction

    /// Creates a new [LocalTransport] of the `service` with the `context` of its calls.
    pub const fn new(service: S, context: S::Context) -> Self {
        Self {
            service,
            context,
            format: Format::Binary,
        }
    }

    /// Sets the `format` of the requests and the responses, which is binary by default.
    pub const fn with_format(mut self, format: Format) -> Self {
        self.format = format;
        self
    }
}

impl<S> Transport for LocalTransport<S>
where
    S: Service,
{
    fn format(&self) -> Format {
        self.format
    }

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
            .handle(&self.context, call, self.format, &request)
            .await?)
    }
}
