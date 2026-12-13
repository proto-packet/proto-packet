using System;

namespace ProtoPacket.Services;

/// <summary>
/// The HTTP reply to a request of a call: its status code, its content type and its body.
/// </summary>
public sealed class HttpReply
{
    /// <summary>
    /// Creates a new reply with a status code, a content type and a body.
    /// </summary>
    public HttpReply(int statusCode, string contentType, byte[] body)
        : this(statusCode, contentType, body, null)
    {
    }

    /// <summary>
    /// Creates a new reply with a status code, a content type, a body and the exception it answers, if any.
    /// </summary>
    public HttpReply(int statusCode, string contentType, byte[] body, Exception? exception)
    {
        ArgumentNullException.ThrowIfNull(contentType);
        ArgumentNullException.ThrowIfNull(body);
        StatusCode = statusCode;
        ContentType = contentType;
        Body = body;
        Exception = exception;
    }

    /// <summary>
    /// Gets the status code. (ex: <c>200</c>)
    /// </summary>
    public int StatusCode { get; }

    /// <summary>
    /// Gets the content type. (ex: <c>application/octet-stream</c>)
    /// </summary>
    public string ContentType { get; }

    /// <summary>
    /// Gets the body.
    /// </summary>
    public byte[] Body { get; }

    /// <summary>
    /// Gets the value of the <c>Allow</c> header, or <c>null</c> if none.
    /// </summary>
    public string? Allow => StatusCode == ServiceErrorReason.MethodNotAllowed.StatusCode
        ? "POST"
        : null;

    /// <summary>
    /// Gets the exception that the reply answers with a <c>500</c>, for the server to log.
    /// </summary>
    /// <remarks>
    /// It is <c>null</c> for any other reply, like that of a <see cref="ServiceException"/>.
    /// </remarks>
    public Exception? Exception { get; }
}
