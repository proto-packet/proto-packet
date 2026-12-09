namespace ProtoPacket.Codecs;

/// <summary>
/// The encoder of an optional value of a value type, which is <c>null</c> when absent.
/// </summary>
/// <remarks>
/// The encoding is that of <see cref="ValueNullableCodec{T, TCodec}"/>.
/// </remarks>
public readonly struct ValueNullableEncoder<T, TEncoder> : IEncoder<T?>
    where T : struct
    where TEncoder : IEncoder<T>
{
    /// <inheritdoc/>
    public static int Size => Optionals.Size<T, TEncoder>();

    /// <inheritdoc/>
    public static void Write(ref PacketWriter writer, T? value, int levels)
    {
        Optionals.Write<T, TEncoder>(ref writer, value.HasValue, value.GetValueOrDefault(), levels);
    }

    /// <summary>
    /// Writes the optional <paramref name="value"/> of a field, whose presence is apart.
    /// </summary>
    public static void WriteField(ref PacketWriter writer, T? value, int levels)
    {
        Optionals.WriteField<T, TEncoder>(
            ref writer, value.HasValue, value.GetValueOrDefault(), levels);
    }
}
