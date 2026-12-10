use crate::service::ServiceError;
use axum::http::request::Parts;
use std::future::Future;

/// An authorizer of the calls of a service, which gets the context of a call from its request.
///
/// # Note
/// - The router runs it before the request is read, so a call that isn't authorized isn't decoded.
/// - The `parts` have the extensions of the request, like the address of the client.
pub trait Authorize: Send + Sync {
    /// The context of a call.
    type Context: Send + Sync;

    /// Authorizes the `call` of the `service` with the `parts` of its request.
    ///
    /// Gets the context of the call.
    ///
    /// # Errors
    /// Returns an error, like `Unauthorized` or `Forbidden`, if the call isn't authorized.
    fn authorize(
        &self,
        service: &str,
        call: &str,
        parts: &Parts,
    ) -> impl Future<Output = Result<Self::Context, ServiceError>> + Send;
}

/// The authorizer of a service without a context, which authorizes every call.
pub(crate) struct NoAuthorization;

impl Authorize for NoAuthorization {
    type Context = ();

    async fn authorize(
        &self,
        _service: &str,
        _call: &str,
        _parts: &Parts,
    ) -> Result<Self::Context, ServiceError> {
        Ok(())
    }
}
