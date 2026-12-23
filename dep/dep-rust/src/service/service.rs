use crate::service::{Format, ServiceError};
use alloc::boxed::Box;
#[cfg(target_has_atomic = "ptr")]
use alloc::sync::Arc;
use alloc::vec::Vec;
use core::future::Future;

/// A service that a transport can serve, which handles a call with its encoded request.
///
/// # Note
/// - The generated code implements this for a wrapper of the trait of a service.
/// - The wrapper of a `Greeter` is a `GreeterService<S>`.
/// - The request and the response are encoded like any other value, with no length.
/// - They can also be in another format.
pub trait Service: Send + Sync {
    /// The context of a call, which the transport gives it. (ex: the user who made it)
    type Context: Send + Sync;

    /// The name of the service, which is its mod path and its type name. (ex: `services.Greeter`)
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

    /// Handles the `call` with its `context` and the `request` in the `format`.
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

impl<S> Service for &S
where
    S: Service + ?Sized,
{
    type Context = S::Context;

    const NAME: &'static str = S::NAME;

    const CALLS: &'static [&'static str] = S::CALLS;

    #[inline]
    fn supports_format(&self, format: Format) -> bool {
        (**self).supports_format(format)
    }

    #[inline]
    fn handle(
        &self,
        context: &Self::Context,
        call: &str,
        format: Format,
        request: &[u8],
    ) -> impl Future<Output = Result<Vec<u8>, ServiceError>> + Send {
        (**self).handle(context, call, format, request)
    }
}

impl<S> Service for Box<S>
where
    S: Service + ?Sized,
{
    type Context = S::Context;

    const NAME: &'static str = S::NAME;

    const CALLS: &'static [&'static str] = S::CALLS;

    #[inline]
    fn supports_format(&self, format: Format) -> bool {
        (**self).supports_format(format)
    }

    #[inline]
    fn handle(
        &self,
        context: &Self::Context,
        call: &str,
        format: Format,
        request: &[u8],
    ) -> impl Future<Output = Result<Vec<u8>, ServiceError>> + Send {
        (**self).handle(context, call, format, request)
    }
}

#[cfg(target_has_atomic = "ptr")]
impl<S> Service for Arc<S>
where
    S: Service + ?Sized,
{
    type Context = S::Context;

    const NAME: &'static str = S::NAME;

    const CALLS: &'static [&'static str] = S::CALLS;

    #[inline]
    fn supports_format(&self, format: Format) -> bool {
        (**self).supports_format(format)
    }

    #[inline]
    fn handle(
        &self,
        context: &Self::Context,
        call: &str,
        format: Format,
        request: &[u8],
    ) -> impl Future<Output = Result<Vec<u8>, ServiceError>> + Send {
        (**self).handle(context, call, format, request)
    }
}
