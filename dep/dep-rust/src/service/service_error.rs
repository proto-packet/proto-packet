use crate::service::ServiceErrorReason;
use alloc::string::String;
use core::fmt::{Display, Formatter};

/// An error of a call of a service.
#[must_use]
#[derive(Clone, Eq, PartialEq, Hash, Debug)]
pub struct ServiceError {
    reason: ServiceErrorReason,
    message: Option<String>,
}

impl ServiceError {
    //! Construction

    /// Creates a new [ServiceError].
    pub const fn new(reason: ServiceErrorReason) -> Self {
        Self {
            reason,
            message: None,
        }
    }

    /// Sets the `message`, which says more than the reason. (ex: why a request is bad)
    pub fn with_message<M>(mut self, message: M) -> Self
    where
        M: Into<String>,
    {
        self.message = Some(message.into());
        self
    }
}

impl From<ServiceErrorReason> for ServiceError {
    fn from(reason: ServiceErrorReason) -> Self {
        Self::new(reason)
    }
}

impl ServiceError {
    //! Properties

    /// Gets the reason.
    pub const fn reason(&self) -> ServiceErrorReason {
        self.reason
    }

    /// Gets the message.
    #[must_use]
    pub fn message(&self) -> Option<&str> {
        self.message.as_deref()
    }
}

impl Display for ServiceError {
    fn fmt(&self, f: &mut Formatter<'_>) -> core::fmt::Result {
        match &self.message {
            Some(message) => write!(f, "{}: {message}", self.reason),
            None => Display::fmt(&self.reason, f),
        }
    }
}

impl core::error::Error for ServiceError {}

#[cfg(feature = "axum")]
impl axum::response::IntoResponse for ServiceError {
    fn into_response(self) -> axum::response::Response {
        let status: axum::http::StatusCode =
            axum::http::StatusCode::from_u16(self.reason().status_code())
                .unwrap_or(axum::http::StatusCode::INTERNAL_SERVER_ERROR);
        let body: String = match self.message() {
            Some(message) => format!("{}: {message}", self.reason().reason_phrase()),
            None => self.reason().reason_phrase().to_string(),
        };
        (status, body).into_response()
    }
}
