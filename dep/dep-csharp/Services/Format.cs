namespace ProtoPacket.Services;

/// <summary>
/// The format of the request and the response of a call.
/// </summary>
/// <remarks>
/// The names and the media types are in <see cref="FormatExtensions"/>.
/// </remarks>
public enum Format
{
    /// <summary>
    /// The binary encoding.
    /// </summary>
    Binary,

    /// <summary>
    /// The JSON text of the codecs.
    /// </summary>
    Json,
}
