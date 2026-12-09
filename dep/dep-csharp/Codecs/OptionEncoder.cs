namespace ProtoPacket.Codecs;

/// <summary>
/// The encoder of an optional value of a type that is optional itself.
/// </summary>
/// <remarks>
/// The encoding is that of <see cref="OptionCodec{T, TCodec}"/>.
/// </remarks>
public readonly struct OptionEncoder<T, TEncoder> : IEncoder<Option<T>>
    where TEncoder : IEncoder<T>
{
    /// <inheritdoc/>
    public static int Size => Optionals.Size<T, TEncoder>();

    /// <inheritdoc/>
    public static void Write(ref PacketWriter writer, Option<T> value, int levels)
    {
        value.TryGetValue(out T? present);
        Optionals.Write<T, TEncoder>(ref writer, value.HasValue, present!, levels);
    }

    /// <summary>
    /// Writes the optional <paramref name="value"/> of a field, whose presence is apart.
    /// </summary>
    public static void WriteField(ref PacketWriter writer, Option<T> value, int levels)
    {
        value.TryGetValue(out T? present);
        Optionals.WriteField<T, TEncoder>(ref writer, value.HasValue, present!, levels);
    }
}
