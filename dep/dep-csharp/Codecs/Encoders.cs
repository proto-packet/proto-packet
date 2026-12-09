namespace ProtoPacket.Codecs;

/// <summary>
/// The calls of encoders, whose members can be implemented explicitly.
/// </summary>
/// <remarks>
/// A builder implements its encoder explicitly, so its members don't take the names of its fields.
/// </remarks>
public static class Encoders
{
    /// <summary>
    /// Writes the <paramref name="value"/> with the <typeparamref name="TEncoder"/>, with the <paramref name="levels"/> left.
    /// </summary>
    /// <exception cref="PacketException">The value can't be encoded.</exception>
    public static void Write<T, TEncoder>(ref PacketWriter writer, T value, int levels)
        where TEncoder : IEncoder<T>
    {
        TEncoder.Write(ref writer, value, levels);
    }
}
