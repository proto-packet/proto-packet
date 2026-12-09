using System;
using System.Collections.Generic;

namespace ProtoPacket.Codecs;

/// <summary>
/// The ref codec of a list, whose ref is a <see cref="ListRef{T, TRef, TCodec}"/>.
/// </summary>
public readonly struct ListRefCodec<T, TRef, TCodec>
    : IRefCodecOf<List<T>, ListRef<T, TRef, TCodec>, ListCodec<T, TCodec>>
    where TCodec : IRefCodec<T, TRef>
{
    /// <inheritdoc/>
    public static void Validate(ReadOnlySpan<byte> source, int levels)
    {
        Elements.ValidateList<T, TRef, TCodec>(source, levels);
    }

    /// <inheritdoc/>
    public static ListRef<T, TRef, TCodec> ReadRef(ReadOnlyMemory<byte> source)
    {
        return ListRef<T, TRef, TCodec>.OfList(source);
    }
}
