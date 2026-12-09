using System;
using System.Collections.Generic;
using System.Runtime.InteropServices;

namespace ProtoPacket.Codecs;

/// <summary>
/// The ref codec of a set, whose ref is a <see cref="SetRef{T, TRef, TCodec}"/>.
/// </summary>
/// <remarks>
/// The elements are decoded to check their order, as <see cref="SetCodec{T, TCodec}"/> reads them.
/// </remarks>
public readonly struct SetRefCodec<T, TRef, TCodec>
    : IRefCodecOf<SortedSet<T>, SetRef<T, TRef, TCodec>, SetCodec<T, TCodec>>
    where TCodec : IRefCodec<T, TRef>
{
    /// <inheritdoc/>
    public static void Validate(ReadOnlySpan<byte> source, int levels)
    {
        List<T> values = [];
        Elements.ReadList<T, TCodec>(source, values, levels);
        if (!Elements.IsStrictlyIncreasing<T, TCodec>(CollectionsMarshal.AsSpan(values)))
        {
            throw new PacketException(PacketError.InvalidSet);
        }
    }

    /// <inheritdoc/>
    public static SetRef<T, TRef, TCodec> ReadRef(ReadOnlyMemory<byte> source)
    {
        return new SetRef<T, TRef, TCodec>(ListRef<T, TRef, TCodec>.OfList(source));
    }
}
