use crate::service::{Format, ServiceError};
use std::future::Future;

/// A service that a transport can serve, which handles a call with its encoded request.
///
/// # Note
/// - The generated code implements this for a wrapper of the trait of a service. (ex:
///   `GreeterService<S>` for a `Greeter`)
/// - The request & the response are encoded like any other value, with no length, or in
///   another format.
pub trait Service: Send + Sync {
    /// The name of the service, which is its mod path & its type name. (ex:
    /// `services.calls.Greeter`)
    const NAME: &'static str;

    /// The names of the calls.
    const CALLS: &'static [&'static str];

    /// Handles the `call` with the `request` in the `format`. Gets the response in the same
    /// format.
    ///
    /// # Errors
    /// Returns an error if there is no such call, if the format isn't supported, if the request
    /// is invalid, or if the call fails.
    fn handle(
        &self,
        call: &str,
        format: Format,
        request: &[u8],
    ) -> impl Future<Output = Result<Vec<u8>, ServiceError>> + Send;
}
