namespace ProtoPacket.Services;

/// <summary>
/// The reason for a service error, which is an HTTP status.
/// </summary>
/// <remarks>
/// <list type="bullet">
/// <item>The HTTP statuses are in <see cref="ServiceErrorReasonExtensions"/>.</item>
/// <item>A reason that isn't a case is an internal server error.</item>
/// </list>
/// </remarks>
public enum ServiceErrorReason
{
    /// <summary>
    /// 400 Bad Request.
    /// </summary>
    BadRequest,

    /// <summary>
    /// 401 Unauthorized.
    /// </summary>
    Unauthorized,

    /// <summary>
    /// 403 Forbidden.
    /// </summary>
    Forbidden,

    /// <summary>
    /// 404 Not Found.
    /// </summary>
    NotFound,

    /// <summary>
    /// 405 Method Not Allowed.
    /// </summary>
    MethodNotAllowed,

    /// <summary>
    /// 408 Request Timeout.
    /// </summary>
    RequestTimeout,

    /// <summary>
    /// 409 Conflict.
    /// </summary>
    Conflict,

    /// <summary>
    /// 415 Unsupported Media Type.
    /// </summary>
    UnsupportedMediaType,

    /// <summary>
    /// 429 Too Many Requests.
    /// </summary>
    TooManyRequests,

    /// <summary>
    /// 500 Internal Server Error.
    /// </summary>
    InternalServerError,

    /// <summary>
    /// 501 Not Implemented.
    /// </summary>
    NotImplemented,

    /// <summary>
    /// 502 Bad Gateway.
    /// </summary>
    BadGateway,

    /// <summary>
    /// 503 Service Unavailable.
    /// </summary>
    ServiceUnavailable,

    /// <summary>
    /// 504 Gateway Timeout.
    /// </summary>
    GatewayTimeout,
}
