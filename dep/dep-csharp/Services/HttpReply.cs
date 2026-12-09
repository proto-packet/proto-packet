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
    {
        ArgumentNullException.ThrowIfNull(contentType);
        ArgumentNullException.ThrowIfNull(body);
        StatusCode = statusCode;
        ContentType = contentType;
        Body = body;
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
}
