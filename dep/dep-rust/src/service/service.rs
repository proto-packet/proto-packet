use crate::service::{Format, ServiceError};
use std::future::Future;

/// A service that a transport can serve, which handles a call with its encoded request.
///
/// # Note
/// - The generated code implements this for a wrapper of the trait of a service.
/// - The wrapper of a `Greeter` is a `GreeterService<S>`.
/// - The request & the response are encoded like any other value, with no length.
/// - They can also be in another format.
pub trait Service: Send + Sync {
    /// The context of a call, which the transport gives it. (ex: the user who made it)
    type Context: Send + Sync;

    /// The name of the service, which is its mod path & its type name. (ex: `services.Greeter`)
    const NAME: &'static str;

    /// The names of the calls.
    const CALLS: &'static [&'static str];

    /// Checks if the service supports the `format`.
    ///
    /// # Note
    /// - The router checks this before reading the request body.
    fn supports_format(&self, format: Format) -> bool {
        let _ = format;
        true
    }

    /// Handles the `call` with its `context` & the `request` in the `format`.
    ///
    /// Gets the response in that format.
    ///
    /// # Errors
    /// - There is no such call, or the format isn't supported.
    /// - The request is invalid, or the call fails.
    fn handle(
        &self,
        context: &Self::Context,
        call: &str,
        format: Format,
        request: &[u8],
    ) -> impl Future<Output = Result<Vec<u8>, ServiceError>> + Send;
}
