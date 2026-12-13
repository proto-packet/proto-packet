use crate::service::ServiceError;
use alloc::boxed::Box;
use core::error::Error;
use core::fmt::{Display, Formatter};

/// An error of a call of a client.
#[must_use]
#[non_exhaustive]
#[derive(Debug)]
pub enum ClientError {
    /// The request can't be encoded.
    InvalidRequest(Box<dyn Error + Send + Sync>),

    /// The call didn't reach the service, or its response didn't come back.
    Transport(Box<dyn Error + Send + Sync>),

    /// The service answered with an error.
    Service(ServiceError),

    /// The response can't be decoded.
    InvalidResponse(Box<dyn Error + Send + Sync>),
}

impl From<ServiceError> for ClientError {
    fn from(error: ServiceError) -> Self {
        Self::Service(error)
    }
}

impl ClientError {
    //! Properties

    /// Gets the error of the service, if the service answered with one.
    #[must_use]
    pub const fn service_error(&self) -> Option<&ServiceError> {
        match self {
            Self::Service(error) => Some(error),
            _ => None,
        }
    }
}

impl Display for ClientError {
    fn fmt(&self, f: &mut Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::InvalidRequest(error) => write!(f, "invalid request: {error}"),
            Self::Transport(error) => write!(f, "transport error: {error}"),
            Self::Service(error) => Display::fmt(error, f),
            Self::InvalidResponse(error) => write!(f, "invalid response: {error}"),
        }
    }
}

impl Error for ClientError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::InvalidRequest(error) | Self::Transport(error) | Self::InvalidResponse(error) => {
                Some(error.as_ref())
            }
            Self::Service(error) => Some(error),
        }
    }
}
