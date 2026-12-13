using System;
using System.Buffers.Binary;

namespace ProtoPacket.Codecs;

/// <summary>
/// The setters of an element of a list, an array or a set, or of an entry of a map.
/// </summary>
/// <remarks>
/// <list type="bullet">
/// <item>An element of an array of a fixed size is set in place.</item>
/// <item>Any other change gets the encoding of the changed value, with the other elements copied as they are.</item>
/// <item>A set or a map keeps the order of its codec, and its keys are decoded to be compared.</item>
/// <item>A value is written like a field of a value at the top, one level below it.</item>
/// <item>An index that isn't of an element is an <see cref="ArgumentOutOfRangeException"/>.</item>
/// </list>
/// </remarks>
public static class ElementSetters
{
    /// <summary>
    /// The size of the end of the keys of a map.
    /// </summary>
    private const int KeysEndSize = 4;

    /// <summary>
    /// Sets the element at the <paramref name="index"/> of the native <paramref name="array"/>.
    /// </summary>
    /// <exception cref="ArgumentOutOfRangeException">The array is absent, or the index isn't of an element.</exception>
    public static void SetElement<T>(T[]? array, int index, T value)
    {
        CheckIndex(index, array?.Length ?? 0);
        array![index] = value;
    }

    /// <summary>
    /// Sets the element at the <paramref name="index"/> of the encoded array of the <paramref name="count"/> of elements of a fixed size.
    /// </summary>
    /// <remarks>
    /// An absent array has a count of 0.
    /// </remarks>
    /// <exception cref="ArgumentOutOfRangeException">The index isn't of an element.</exception>
    /// <exception cref="PacketException">The value can't be encoded.</exception>
    public static void SetArrayElement<T, TCodec>(Span<byte> array, int count, int index, T value)
        where TCodec : IEncoder<T>
    {
        CheckIndex(index, count);
        if (TCodec.IsBit)
        {
            Structs.SetBit(array, index >> 3, index & 7, TCodec.ToBit(value));
            return;
        }
        Structs.SetValue<T, TCodec>(array.Slice(index * TCodec.Size, TCodec.Size), value);
    }

    /// <summary>
    /// Gets the encoded <paramref name="list"/> with the element at the <paramref name="index"/> set to the <paramref name="value"/>.
    /// </summary>
    /// <exception cref="ArgumentOutOfRangeException">The index isn't of an element.</exception>
    /// <exception cref="PacketException">The value can't be encoded, or the list would be too large.</exception>
    public static byte[] ListWith<T, TCodec>(ReadOnlySpan<byte> list, int index, T value)
        where TCodec : ICodec<T>
    {
        Encoded<T, TCodec> elements = Encoded<T, TCodec>.OfList(list);
        CheckIndex(index, elements.Count);
        return WriteList(elements, new Edit(index, 0), value);
    }

    /// <summary>
    /// Gets the encoded <paramref name="array"/> of the <paramref name="count"/> of elements with the element at the <paramref name="index"/> set to the <paramref name="value"/>.
    /// </summary>
    /// <remarks>
    /// An absent array has a count of 0.
    /// </remarks>
    /// <exception cref="ArgumentOutOfRangeException">The index isn't of an element.</exception>
    /// <exception cref="PacketException">The value can't be encoded, or the array would be too large.</exception>
    public static byte[] ArrayWith<T, TCodec>(ReadOnlySpan<byte> array, int count, int index, T value)
        where TCodec : ICodec<T>
    {
        CheckIndex(index, count);
        Encoded<T, TCodec> elements = Encoded<T, TCodec>.OfArray(array, count);
        PacketWriter writer = new PacketWriter(array.Length + PacketWriter.DefaultCapacity);
        try
        {
            WriteElements(ref writer, elements, new Edit(index, 0), value, false);
            return writer.Written.ToArray();
        }
        finally
        {
            writer.Dispose();
        }
    }

    /// <summary>
    /// Gets the encoded <paramref name="set"/> with the <paramref name="value"/> added. Returns <c>null</c> if it is in the set.
    /// </summary>
    /// <exception cref="PacketException">The value can't be encoded, or the set would be too large.</exception>
    public static byte[]? SetWith<T, TCodec>(ReadOnlySpan<byte> set, T value)
        where TCodec : ICodec<T>
    {
        Encoded<T, TCodec> elements = Encoded<T, TCodec>.OfList(set);
        int index = elements.Find(value);
        return index >= 0 ? null : WriteList(elements, new Edit(~index, 1), value);
    }

    /// <summary>
    /// Gets the encoded <paramref name="set"/> without the <paramref name="value"/>. Returns <c>null</c> if it isn't in the set.
    /// </summary>
    /// <exception cref="PacketException">The set can't be encoded again.</exception>
    public static byte[]? SetWithout<T, TCodec>(ReadOnlySpan<byte> set, T value)
        where TCodec : ICodec<T>
    {
        Encoded<T, TCodec> elements = Encoded<T, TCodec>.OfList(set);
        int index = elements.Find(value);
        return index < 0 ? null : WriteList(elements, new Edit(index, -1), value);
    }

    /// <summary>
    /// Gets the encoded <paramref name="map"/> with the <paramref name="key"/> set to the <paramref name="value"/>.
    /// </summary>
    /// <remarks>
    /// A key that isn't in the map is added in the order of the keys.
    /// </remarks>
    /// <exception cref="PacketException">The key or the value can't be encoded, or the map would be too large.</exception>
    public static byte[] MapWith<TKey, TKeyCodec, TValue, TValueCodec>(
        ReadOnlySpan<byte> map, TKey key, TValue value)
        where TKeyCodec : ICodec<TKey>
        where TValueCodec : ICodec<TValue>
    {
        Entries(map, out ReadOnlySpan<byte> keyBytes, out ReadOnlySpan<byte> valueBytes);
        Encoded<TKey, TKeyCodec> keys = Encoded<TKey, TKeyCodec>.OfList(keyBytes);
        Encoded<TValue, TValueCodec> values = Encoded<TValue, TValueCodec>.OfArray(valueBytes, keys.Count);
        int index = keys.Find(key);
        if (index >= 0)
        {
            return WriteMap(map.Length, keys, Edit.None, key, values, new Edit(index, 0), value);
        }
        Edit inserted = new Edit(~index, 1);
        return WriteMap(map.Length, keys, inserted, key, values, inserted, value);
    }

    /// <summary>
    /// Gets the encoded <paramref name="map"/> without the entry of the <paramref name="key"/>. Returns <c>null</c> if it isn't in the map.
    /// </summary>
    /// <exception cref="PacketException">The map can't be encoded again.</exception>
    public static byte[]? MapWithout<TKey, TKeyCodec, TValue, TValueCodec>(
        ReadOnlySpan<byte> map, TKey key)
        where TKeyCodec : ICodec<TKey>
        where TValueCodec : ICodec<TValue>
    {
        Entries(map, out ReadOnlySpan<byte> keyBytes, out ReadOnlySpan<byte> valueBytes);
        Encoded<TKey, TKeyCodec> keys = Encoded<TKey, TKeyCodec>.OfList(keyBytes);
        Encoded<TValue, TValueCodec> values = Encoded<TValue, TValueCodec>.OfArray(valueBytes, keys.Count);
        int index = keys.Find(key);
        if (index < 0)
        {
            return null;
        }
        Edit removed = new Edit(index, -1);
        return WriteMap(map.Length, keys, removed, key, values, removed, default!);
    }

    /// <summary>
    /// Checks the <paramref name="index"/> is of one of the <paramref name="count"/> of elements.
    /// </summary>
    /// <exception cref="ArgumentOutOfRangeException">The index isn't of an element.</exception>
    private static void CheckIndex(int index, int count)
    {
        if ((uint)index >= (uint)count)
        {
            throw new ArgumentOutOfRangeException(nameof(index));
        }
    }

    /// <summary>
    /// Gets the keys and the values of the valid encoded <paramref name="map"/>.
    /// </summary>
    private static void Entries(
        ReadOnlySpan<byte> map, out ReadOnlySpan<byte> keys, out ReadOnlySpan<byte> values)
    {
        if (map.IsEmpty)
        {
            keys = default;
            values = default;
            return;
        }
        int keysEnd = (int)BinaryPrimitives.ReadUInt32LittleEndian(map);
        keys = map[KeysEndSize..keysEnd];
        values = map[keysEnd..];
    }

    /// <summary>
    /// Writes the list of the <paramref name="elements"/> with the <paramref name="edit"/> of the <paramref name="value"/>.
    /// </summary>
    private static byte[] WriteList<T, TCodec>(Encoded<T, TCodec> elements, Edit edit, T value)
        where TCodec : ICodec<T>
    {
        PacketWriter writer = new PacketWriter(elements.Length + PacketWriter.DefaultCapacity);
        try
        {
            WriteElements(ref writer, elements, edit, value, true);
            return writer.Written.ToArray();
        }
        finally
        {
            writer.Dispose();
        }
    }

    /// <summary>
    /// Writes the map of the <paramref name="keys"/> and the <paramref name="values"/>, each with its edit.
    /// </summary>
    /// <remarks>
    /// A map without entries is no bytes.
    /// </remarks>
    private static byte[] WriteMap<TKey, TKeyCodec, TValue, TValueCodec>(
        int length,
        Encoded<TKey, TKeyCodec> keys,
        Edit keyEdit,
        TKey key,
        Encoded<TValue, TValueCodec> values,
        Edit valueEdit,
        TValue value)
        where TKeyCodec : ICodec<TKey>
        where TValueCodec : ICodec<TValue>
    {
        if (keys.Count + keyEdit.Delta == 0)
        {
            return [];
        }
        PacketWriter writer = new PacketWriter(length + PacketWriter.DefaultCapacity);
        try
        {
            int start = writer.Position;
            writer.WriteZeros(KeysEndSize);
            WriteElements(ref writer, keys, keyEdit, key, true);
            writer.SetU32(start, (uint)(writer.Position - start));
            WriteElements(ref writer, values, valueEdit, value, false);
            return writer.Written.ToArray();
        }
        finally
        {
            writer.Dispose();
        }
    }

    /// <summary>
    /// Writes the <paramref name="elements"/> with the <paramref name="edit"/> of the <paramref name="value"/>, as a list or an array.
    /// </summary>
    /// <remarks>
    /// The elements are written like <see cref="Elements.WriteList"/> and <see cref="Elements.WriteArray"/> write them.
    /// </remarks>
    private static void WriteElements<T, TCodec>(
        ref PacketWriter writer, Encoded<T, TCodec> elements, Edit edit, T value, bool isList)
        where TCodec : ICodec<T>
    {
        int count = elements.Count + edit.Delta;
        if (isList && count == 0)
        {
            return;
        }
        int levels = Codec.Below(Codec.MaxLevels);
        if (TCodec.IsBit)
        {
            WriteBits(ref writer, elements, edit, value, isList);
        }
        else if (TCodec.Size > 0 || (!isList && TCodec.Size == 0))
        {
            for (int index = 0; index < count; index++)
            {
                WriteElement(ref writer, elements, edit.Source(index), value, levels);
            }
        }
        else if (count > 0)
        {
            if (isList)
            {
                writer.WriteU32((uint)count);
            }
            int ends = writer.Position;
            writer.WriteZeros(Ends.Size(count));
            for (int index = 0; index < count; index++)
            {
                WriteElement(ref writer, elements, edit.Source(index), value, levels);
                if (index + 1 < count)
                {
                    writer.SetEnd(ends, index);
                }
            }
        }
    }

    /// <summary>
    /// Writes the element at the <paramref name="source"/> index of the <paramref name="elements"/>, or the <paramref name="value"/> when it is -1.
    /// </summary>
    private static void WriteElement<T, TCodec>(
        ref PacketWriter writer, Encoded<T, TCodec> elements, int source, T value, int levels)
        where TCodec : ICodec<T>
    {
        if (source < 0)
        {
            TCodec.Write(ref writer, value, levels);
        }
        else
        {
            writer.WriteBytes(elements.Bytes(source));
        }
    }

    /// <summary>
    /// Writes the bits of the <paramref name="elements"/> with the <paramref name="edit"/>, then a 1 bit if <paramref name="isList"/>.
    /// </summary>
    private static void WriteBits<T, TCodec>(
        ref PacketWriter writer, Encoded<T, TCodec> elements, Edit edit, T value, bool isList)
        where TCodec : ICodec<T>
    {
        int count = elements.Count + edit.Delta;
        int length = isList ? (count >> 3) + 1 : (int)(((long)count + 7) >> 3);
        Span<byte> target = writer.Reserve(length);
        target.Clear();
        for (int index = 0; index < count; index++)
        {
            int source = edit.Source(index);
            if (source < 0 ? TCodec.ToBit(value) : elements.Bit(source))
            {
                target[index >> 3] |= (byte)(1 << (index & 7));
            }
        }
        if (isList)
        {
            target[count >> 3] |= (byte)(1 << (count & 7));
        }
    }

    /// <summary>
    /// A change of one element: the element at the <see cref="Index"/> is set, inserted or removed.
    /// </summary>
    /// <param name="Index">The index of the element, in the elements before the change.</param>
    /// <param name="Delta">The change of the count: 0 to set, 1 to insert and -1 to remove.</param>
    private readonly record struct Edit(int Index, int Delta)
    {
        /// <summary>
        /// Gets the change of no element.
        /// </summary>
        public static Edit None => new Edit(-1, 0);

        /// <summary>
        /// Gets the index of the element before the change at the <paramref name="index"/> after it, or -1 for the new value.
        /// </summary>
        public int Source(int index)
        {
            if (index < Index)
            {
                return index;
            }
            if (index == Index && Delta >= 0)
            {
                return -1;
            }
            return index - Delta;
        }
    }

    /// <summary>
    /// The valid encoded elements of a list or an array.
    /// </summary>
    private readonly ref struct Encoded<T, TCodec>
        where TCodec : ICodec<T>
    {
        private readonly ReadOnlySpan<byte> _elements;
        private readonly bool _isEnded;

        /// <summary>
        /// Creates the elements of the <paramref name="elements"/>, which have an end list if <paramref name="isEnded"/>.
        /// </summary>
        private Encoded(ReadOnlySpan<byte> elements, int count, bool isEnded, int length)
        {
            _elements = elements;
            Count = count;
            _isEnded = isEnded;
            Length = length;
        }

        /// <summary>
        /// Gets the number of elements.
        /// </summary>
        public int Count { get; }

        /// <summary>
        /// Gets the length of the encoding of the elements.
        /// </summary>
        public int Length { get; }

        /// <summary>
        /// Gets the elements of the valid list of the <paramref name="source"/>.
        /// </summary>
        public static Encoded<T, TCodec> OfList(ReadOnlySpan<byte> source)
        {
            int count = Elements.ListCount<T, TCodec>(source);
            if (TCodec.IsBit || TCodec.Size > 0 || count == 0)
            {
                return new Encoded<T, TCodec>(source, count, false, source.Length);
            }
            return new Encoded<T, TCodec>(source[Elements.CountSize..], count, true, source.Length);
        }

        /// <summary>
        /// Gets the <paramref name="count"/> of elements of the valid array of the <paramref name="source"/>.
        /// </summary>
        public static Encoded<T, TCodec> OfArray(ReadOnlySpan<byte> source, int count)
        {
            bool isEnded = !TCodec.IsBit && TCodec.Size < 0 && count > 0;
            return new Encoded<T, TCodec>(source, count, isEnded, source.Length);
        }

        /// <summary>
        /// Gets the bytes of the element at the <paramref name="index"/>, which isn't a bit.
        /// </summary>
        public ReadOnlySpan<byte> Bytes(int index)
        {
            if (_isEnded)
            {
                return Ends.Value(_elements, Count, index);
            }
            int size = TCodec.Size;
            return _elements.Slice(index * size, size);
        }

        /// <summary>
        /// Gets the bit of the bit element at the <paramref name="index"/>.
        /// </summary>
        public bool Bit(int index)
        {
            return (_elements[index >> 3] & (1 << (index & 7))) != 0;
        }

        /// <summary>
        /// Finds the <paramref name="value"/> in the strictly increasing elements. Gets its index, or the complement of where it would go.
        /// </summary>
        public int Find(T value)
        {
            int low = 0;
            int high = Count - 1;
            while (low <= high)
            {
                int middle = low + ((high - low) >> 1);
                int order = TCodec.Compare(Decode(middle), value);
                if (order == 0)
                {
                    return middle;
                }
                if (order < 0)
                {
                    low = middle + 1;
                }
                else
                {
                    high = middle - 1;
                }
            }
            return ~low;
        }

        /// <summary>
        /// Decodes the element at the <paramref name="index"/>.
        /// </summary>
        private T Decode(int index)
        {
            if (TCodec.IsBit)
            {
                return TCodec.FromBit(Bit(index));
            }
            return TCodec.Read(Bytes(index), Codec.MaxLevels);
        }
    }
}
