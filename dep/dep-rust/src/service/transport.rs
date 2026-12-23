use crate::service::{ClientError, Format};
use alloc::boxed::Box;
#[cfg(target_has_atomic = "ptr")]
use alloc::sync::Arc;
use alloc::vec::Vec;
use core::future::Future;

/// A transport of the calls of a client, which sends a call to its service and gets its response.
///
/// # Note
/// - The request and the response are in the format of the transport.
pub trait Transport: Send + Sync {
    /// Gets the format of the requests and the responses, which is binary unless the transport
    /// says.
    fn format(&self) -> Format {
        Format::Binary
    }

    /// Calls the `call` of the `service` with the `request`. (ex: `services.Greeter` and `greet`)
    ///
    /// Gets the response.
    ///
    /// # Errors
    /// - `Transport` when the call didn't reach the service, or its response didn't come back.
    /// - `Service` when the service answered with an error.
    fn call(
        &self,
        service: &str,
        call: &str,
        request: Vec<u8>,
    ) -> impl Future<Output = Result<Vec<u8>, ClientError>> + Send;
}

impl<T> Transport for &T
where
    T: Transport + ?Sized,
{
    #[inline]
    fn format(&self) -> Format {
        (**self).format()
    }

    #[inline]
    fn call(
        &self,
        service: &str,
        call: &str,
        request: Vec<u8>,
    ) -> impl Future<Output = Result<Vec<u8>, ClientError>> + Send {
        (**self).call(service, call, request)
    }
}

impl<T> Transport for Box<T>
where
    T: Transport + ?Sized,
{
    #[inline]
    fn format(&self) -> Format {
        (**self).format()
    }

    #[inline]
    fn call(
        &self,
        service: &str,
        call: &str,
        request: Vec<u8>,
    ) -> impl Future<Output = Result<Vec<u8>, ClientError>> + Send {
        (**self).call(service, call, request)
    }
}

#[cfg(target_has_atomic = "ptr")]
impl<T> Transport for Arc<T>
where
    T: Transport + ?Sized,
{
    #[inline]
    fn format(&self) -> Format {
        (**self).format()
    }

    #[inline]
    fn call(
        &self,
        service: &str,
        call: &str,
        request: Vec<u8>,
    ) -> impl Future<Output = Result<Vec<u8>, ClientError>> + Send {
        (**self).call(service, call, request)
    }
}
