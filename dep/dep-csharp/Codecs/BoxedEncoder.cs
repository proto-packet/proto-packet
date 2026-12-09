namespace ProtoPacket.Codecs;

/// <summary>
/// The encoder of a boxed value, which is encoded like the value.
/// </summary>
public readonly struct BoxedEncoder<T, TEncoder> : IEncoder<Boxed<T>>
    where TEncoder : IEncoder<T>
{
    /// <inheritdoc/>
    public static int Size => TEncoder.Size;

    /// <inheritdoc/>
    public static bool IsNeverZero => TEncoder.IsNeverZero;

    /// <inheritdoc/>
    public static void Write(ref PacketWriter writer, Boxed<T> value, int levels)
    {
        TEncoder.Write(ref writer, value.Value, levels);
    }
}
