use core::fmt::{Display, Formatter};

/// The reason for a service error, which is an HTTP status.
#[must_use]
#[non_exhaustive]
#[derive(Copy, Clone, Eq, PartialEq, Hash, Debug)]
pub enum ServiceErrorReason {
    /// 400 Bad Request.
    BadRequest,

    /// 401 Unauthorized.
    Unauthorized,

    /// 403 Forbidden.
    Forbidden,

    /// 404 Not Found.
    NotFound,

    /// 405 Method Not Allowed.
    MethodNotAllowed,

    /// 408 Request Timeout.
    RequestTimeout,

    /// 409 Conflict.
    Conflict,

    /// 415 Unsupported Media Type.
    UnsupportedMediaType,

    /// 429 Too Many Requests.
    TooManyRequests,

    /// 500 Internal Server Error.
    InternalServerError,

    /// 501 Not Implemented.
    NotImplemented,

    /// 502 Bad Gateway.
    BadGateway,

    /// 503 Service Unavailable.
    ServiceUnavailable,

    /// 504 Gateway Timeout.
    GatewayTimeout,
}

impl ServiceErrorReason {
    //! Construction

    /// Gets the reason with the HTTP `status_code`.
    #[must_use]
    pub const fn from_status_code(status_code: u16) -> Option<Self> {
        match status_code {
            400 => Some(Self::BadRequest),
            401 => Some(Self::Unauthorized),
            403 => Some(Self::Forbidden),
            404 => Some(Self::NotFound),
            405 => Some(Self::MethodNotAllowed),
            408 => Some(Self::RequestTimeout),
            409 => Some(Self::Conflict),
            415 => Some(Self::UnsupportedMediaType),
            429 => Some(Self::TooManyRequests),
            500 => Some(Self::InternalServerError),
            501 => Some(Self::NotImplemented),
            502 => Some(Self::BadGateway),
            503 => Some(Self::ServiceUnavailable),
            504 => Some(Self::GatewayTimeout),
            _ => None,
        }
    }
}

impl ServiceErrorReason {
    //! Properties

    /// Gets the HTTP status code.
    #[must_use]
    pub const fn status_code(self) -> u16 {
        match self {
            Self::BadRequest => 400,
            Self::Unauthorized => 401,
            Self::Forbidden => 403,
            Self::NotFound => 404,
            Self::MethodNotAllowed => 405,
            Self::RequestTimeout => 408,
            Self::Conflict => 409,
            Self::UnsupportedMediaType => 415,
            Self::TooManyRequests => 429,
            Self::InternalServerError => 500,
            Self::NotImplemented => 501,
            Self::BadGateway => 502,
            Self::ServiceUnavailable => 503,
            Self::GatewayTimeout => 504,
        }
    }

    /// Gets the HTTP reason phrase. (ex: `Not Found`)
    #[must_use]
    pub const fn reason_phrase(self) -> &'static str {
        match self {
            Self::BadRequest => "Bad Request",
            Self::Unauthorized => "Unauthorized",
            Self::Forbidden => "Forbidden",
            Self::NotFound => "Not Found",
            Self::MethodNotAllowed => "Method Not Allowed",
            Self::RequestTimeout => "Request Timeout",
            Self::Conflict => "Conflict",
            Self::UnsupportedMediaType => "Unsupported Media Type",
            Self::TooManyRequests => "Too Many Requests",
            Self::InternalServerError => "Internal Server Error",
            Self::NotImplemented => "Not Implemented",
            Self::BadGateway => "Bad Gateway",
            Self::ServiceUnavailable => "Service Unavailable",
            Self::GatewayTimeout => "Gateway Timeout",
        }
    }
}

impl Display for ServiceErrorReason {
    fn fmt(&self, f: &mut Formatter<'_>) -> core::fmt::Result {
        write!(f, "{} {}", self.status_code(), self.reason_phrase())
    }
}
