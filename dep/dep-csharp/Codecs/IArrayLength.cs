namespace ProtoPacket.Codecs;

/// <summary>
/// The length of the arrays of a type, for the codec of their type.
/// </summary>
public interface IArrayLength
{
    /// <summary>
    /// Gets the length.
    /// </summary>
    static abstract int Length { get; }
}
