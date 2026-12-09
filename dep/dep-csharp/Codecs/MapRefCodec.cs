using System;
using System.Buffers.Binary;
using System.Collections.Generic;
using System.Runtime.InteropServices;

namespace ProtoPacket.Codecs;

/// <summary>
/// The ref codec of a map, whose ref is a <see cref="MapRef{TKey, TKeyRef, TKeyCodec, TValue, TValueRef, TValueCodec}"/>.
/// </summary>
/// <remarks>
/// The keys are decoded to check their order, as <see cref="MapCodec{TKey, TValue, TKeyCodec, TValueCodec}"/> reads them.
/// </remarks>
public readonly struct MapRefCodec<TKey, TKeyRef, TKeyCodec, TValue, TValueRef, TValueCodec>
    : IRefCodecOf<
        SortedDictionary<TKey, TValue>,
        MapRef<TKey, TKeyRef, TKeyCodec, TValue, TValueRef, TValueCodec>,
        MapCodec<TKey, TValue, TKeyCodec, TValueCodec>>
    where TKey : notnull
    where TKeyCodec : IRefCodec<TKey, TKeyRef>
    where TValueCodec : IRefCodec<TValue, TValueRef>
{
    /// <summary>
    /// The size of the end of the keys.
    /// </summary>
    private const int KeysEndSize = 4;

    /// <inheritdoc/>
    public static void Validate(ReadOnlySpan<byte> source, int levels)
    {
        if (source.IsEmpty)
        {
            return;
        }
        Check.AtLeast(source, KeysEndSize);
        uint keysEnd = BinaryPrimitives.ReadUInt32LittleEndian(source);
        if (keysEnd <= KeysEndSize || keysEnd > (uint)source.Length)
        {
            throw new PacketException(PacketError.InvalidMap);
        }
        List<TKey> keys = [];
        Elements.ReadList<TKey, TKeyCodec>(source[KeysEndSize..(int)keysEnd], keys, levels);
        Elements.ValidateArray<TValue, TValueRef, TValueCodec>(
            source[(int)keysEnd..], keys.Count, levels);
        if (!Elements.IsStrictlyIncreasing<TKey, TKeyCodec>(CollectionsMarshal.AsSpan(keys)))
        {
            throw new PacketException(PacketError.InvalidMap);
        }
    }

    /// <inheritdoc/>
    public static MapRef<TKey, TKeyRef, TKeyCodec, TValue, TValueRef, TValueCodec> ReadRef(
        ReadOnlyMemory<byte> source)
    {
        if (source.IsEmpty)
        {
            return default;
        }
        int keysEnd = (int)BinaryPrimitives.ReadUInt32LittleEndian(source.Span);
        ListRef<TKey, TKeyRef, TKeyCodec> keys =
            ListRef<TKey, TKeyRef, TKeyCodec>.OfList(source[KeysEndSize..keysEnd]);
        ListRef<TValue, TValueRef, TValueCodec> values =
            ListRef<TValue, TValueRef, TValueCodec>.OfArray(source[keysEnd..], keys.Count);
        return new MapRef<TKey, TKeyRef, TKeyCodec, TValue, TValueRef, TValueCodec>(keys, values);
    }
}
