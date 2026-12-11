namespace ProtoPacket.Services;

/// <summary>
/// The HTTP statuses of the reasons for service errors.
/// </summary>
public static class ServiceErrorReasonExtensions
{
    /// <param name="reason">The reason.</param>
    extension(ServiceErrorReason reason)
    {
        /// <summary>
        /// Gets the HTTP status code. (ex: <c>404</c>)
        /// </summary>
        public int StatusCode
        {
            get
            {
                return reason switch
                {
                    ServiceErrorReason.BadRequest => 400,
                    ServiceErrorReason.Unauthorized => 401,
                    ServiceErrorReason.Forbidden => 403,
                    ServiceErrorReason.NotFound => 404,
                    ServiceErrorReason.MethodNotAllowed => 405,
                    ServiceErrorReason.RequestTimeout => 408,
                    ServiceErrorReason.Conflict => 409,
                    ServiceErrorReason.UnsupportedMediaType => 415,
                    ServiceErrorReason.TooManyRequests => 429,
                    ServiceErrorReason.InternalServerError => 500,
                    ServiceErrorReason.NotImplemented => 501,
                    ServiceErrorReason.BadGateway => 502,
                    ServiceErrorReason.ServiceUnavailable => 503,
                    ServiceErrorReason.GatewayTimeout => 504,
                    _ => 500,
                };
            }
        }

        /// <summary>
        /// Gets the HTTP reason phrase. (ex: <c>Not Found</c>)
        /// </summary>
        public string ReasonPhrase
        {
            get
            {
                return reason switch
                {
                    ServiceErrorReason.BadRequest => "Bad Request",
                    ServiceErrorReason.Unauthorized => "Unauthorized",
                    ServiceErrorReason.Forbidden => "Forbidden",
                    ServiceErrorReason.NotFound => "Not Found",
                    ServiceErrorReason.MethodNotAllowed => "Method Not Allowed",
                    ServiceErrorReason.RequestTimeout => "Request Timeout",
                    ServiceErrorReason.Conflict => "Conflict",
                    ServiceErrorReason.UnsupportedMediaType => "Unsupported Media Type",
                    ServiceErrorReason.TooManyRequests => "Too Many Requests",
                    ServiceErrorReason.InternalServerError => "Internal Server Error",
                    ServiceErrorReason.NotImplemented => "Not Implemented",
                    ServiceErrorReason.BadGateway => "Bad Gateway",
                    ServiceErrorReason.ServiceUnavailable => "Service Unavailable",
                    ServiceErrorReason.GatewayTimeout => "Gateway Timeout",
                    _ => "Internal Server Error",
                };
            }
        }

        /// <summary>
        /// Gets the text of the HTTP status. (ex: <c>404 Not Found</c>)
        /// </summary>
        public string Text => $"{reason.StatusCode} {reason.ReasonPhrase}";

        /// <summary>
        /// Gets the reason with the HTTP <paramref name="statusCode"/>. (ex: <c>404</c>)
        /// </summary>
        public static ServiceErrorReason? FromStatusCode(int statusCode)
        {
            return statusCode switch
            {
                400 => ServiceErrorReason.BadRequest,
                401 => ServiceErrorReason.Unauthorized,
                403 => ServiceErrorReason.Forbidden,
                404 => ServiceErrorReason.NotFound,
                405 => ServiceErrorReason.MethodNotAllowed,
                408 => ServiceErrorReason.RequestTimeout,
                409 => ServiceErrorReason.Conflict,
                415 => ServiceErrorReason.UnsupportedMediaType,
                429 => ServiceErrorReason.TooManyRequests,
                500 => ServiceErrorReason.InternalServerError,
                501 => ServiceErrorReason.NotImplemented,
                502 => ServiceErrorReason.BadGateway,
                503 => ServiceErrorReason.ServiceUnavailable,
                504 => ServiceErrorReason.GatewayTimeout,
                _ => null,
            };
        }
    }
}
