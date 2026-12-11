namespace ProtoPacket.Services;

/// <summary>
/// The kind of an error of a call of a client.
/// </summary>
public enum ClientErrorKind
{
    /// <summary>
    /// The request can't be encoded.
    /// </summary>
    InvalidRequest,

    /// <summary>
    /// The call didn't reach the service, or its response didn't come back.
    /// </summary>
    Transport,

    /// <summary>
    /// The service answered with an error.
    /// </summary>
    Service,

    /// <summary>
    /// The response can't be decoded.
    /// </summary>
    InvalidResponse,
}
