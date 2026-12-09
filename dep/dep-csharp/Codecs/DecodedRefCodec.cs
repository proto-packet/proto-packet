using System;

namespace ProtoPacket.Codecs;

/// <summary>
/// The ref codec of a type whose ref is the decoded value, as a number, an enum or a time is.
/// </summary>
/// <remarks>
/// The value is validated by reading it, which allocates nothing for such a type.
/// </remarks>
public readonly struct DecodedRefCodec<T, TCodec> : IRefCodecOf<T, T, TCodec>
    where TCodec : ICodec<T>
{
    /// <inheritdoc/>
    public static void Validate(ReadOnlySpan<byte> source, int levels)
    {
        _ = TCodec.Read(source, levels);
    }

    /// <inheritdoc/>
    public static T ReadRef(ReadOnlyMemory<byte> source)
    {
        return TCodec.Read(source.Span, Codec.MaxLevels);
    }

    /// <inheritdoc/>
    public static T ReadRefBit(bool bit)
    {
        return TCodec.FromBit(bit);
    }
}
