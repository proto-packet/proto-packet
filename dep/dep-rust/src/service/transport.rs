use crate::service::{ClientError, Format};
use std::future::Future;

/// A transport of the calls of a client, which sends a call to its service & gets its response.
///
/// # Note
/// - The request & the response are in the format of the transport.
pub trait Transport: Send + Sync {
    /// Gets the format of the requests & the responses, which is binary unless the transport says.
    fn format(&self) -> Format {
        Format::Binary
    }

    /// Calls the `call` of the `service` with the `request`. (ex: `services.Greeter` & `greet`)
    ///
    /// Gets the response.
    ///
    /// # Errors
    /// - `Transport`: the call didn't reach the service, or its response didn't come back.
    /// - `Service`: the service answered with an error.
    fn call(
        &self,
        service: &str,
        call: &str,
        request: Vec<u8>,
    ) -> impl Future<Output = Result<Vec<u8>, ClientError>> + Send;
}
