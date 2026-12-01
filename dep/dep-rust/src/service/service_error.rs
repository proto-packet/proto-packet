use crate::service::ServiceErrorReason;
use std::fmt::{Display, Formatter};

/// An error of a call of a service.
#[must_use]
#[derive(Copy, Clone, Eq, PartialEq, Hash, Debug)]
pub struct ServiceError {
    reason: ServiceErrorReason,
}

impl ServiceError {
    //! Construction

    /// Creates a new [ServiceError].
    pub const fn new(reason: ServiceErrorReason) -> Self {
        Self { reason }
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
}

impl Display for ServiceError {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        Display::fmt(&self.reason, f)
    }
}

impl std::error::Error for ServiceError {}

#[cfg(feature = "axum")]
impl axum::response::IntoResponse for ServiceError {
    fn into_response(self) -> axum::response::Response {
        let status: axum::http::StatusCode =
            axum::http::StatusCode::from_u16(self.reason().status_code())
                .unwrap_or(axum::http::StatusCode::INTERNAL_SERVER_ERROR);
        (status, self.reason().reason_phrase()).into_response()
    }
}
