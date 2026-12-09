using System;

namespace ProtoPacket.Codecs;

/// <summary>
/// The ref codec of an array, whose ref is a <see cref="ListRef{T, TRef, TCodec}"/>.
/// </summary>
public readonly struct ArrayRefCodec<T, TRef, TCodec, TLength>
    : IRefCodecOf<T[], ListRef<T, TRef, TCodec>, ArrayCodec<T, TCodec, TLength>>
    where TCodec : IRefCodec<T, TRef>
    where TLength : IArrayLength
{
    /// <inheritdoc/>
    public static void Validate(ReadOnlySpan<byte> source, int levels)
    {
        Elements.ValidateArray<T, TRef, TCodec>(source, TLength.Length, levels);
    }

    /// <inheritdoc/>
    public static ListRef<T, TRef, TCodec> ReadRef(ReadOnlyMemory<byte> source)
    {
        return ListRef<T, TRef, TCodec>.OfArray(source, TLength.Length);
    }
}
