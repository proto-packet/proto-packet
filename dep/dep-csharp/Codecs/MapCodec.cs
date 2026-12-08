using System;
using System.Buffers;
using System.Buffers.Binary;
using System.Collections.Generic;
using System.Runtime.CompilerServices;
using System.Runtime.InteropServices;
using System.Text.Json;

namespace ProtoPacket.Codecs;

/// <summary>
/// The codec of a map, of the keys and the values of their codecs.
/// </summary>
/// <remarks>
/// <list type="bullet">
/// <item>A map without entries is no bytes.</item>
/// <item>Any other map is the <c>u32</c> end of its keys, its keys, and its values.</item>
/// <item>The keys are stored like a list, and the values like an array.</item>
/// <item>The keys are strictly increasing in the order of their codec.</item>
/// <item>In JSON, a map of text keys is an object, and any other is a list of its entries.</item>
/// </list>
/// </remarks>
public readonly struct MapCodec<TKey, TValue, TKeyCodec, TValueCodec>
    : ICodec<SortedDictionary<TKey, TValue>>
    where TKey : notnull
    where TKeyCodec : ICodec<TKey>
    where TValueCodec : ICodec<TValue>
{
    /// <summary>
    /// The size of the end of the keys.
    /// </summary>
    private const int KeysEndSize = 4;

    /// <inheritdoc/>
    public static int Size => Codec.VariableSize;

    /// <summary>
    /// Creates a new empty map with the order of the key codec.
    /// </summary>
    public static SortedDictionary<TKey, TValue> Create()
    {
        return new SortedDictionary<TKey, TValue>(CodecComparer<TKey, TKeyCodec>.Instance);
    }

    /// <inheritdoc/>
    public static void Write(
        ref PacketWriter writer, SortedDictionary<TKey, TValue> value, int levels)
    {
        if (value.Count == 0)
        {
            return;
        }
        Entries entries = Ordered(value);
        try
        {
            int start = writer.Position;
            writer.WriteZeros(KeysEndSize);
            Elements.WriteList<TKey, TKeyCodec>(ref writer, entries.Keys, levels);
            writer.SetU32(start, (uint)(writer.Position - start));
            Elements.WriteArray<TValue, TValueCodec>(ref writer, entries.Values, levels);
        }
        finally
        {
            entries.Return();
        }
    }

    /// <inheritdoc/>
    public static SortedDictionary<TKey, TValue> Read(ReadOnlySpan<byte> source, int levels)
    {
        SortedDictionary<TKey, TValue> value = Create();
        if (source.IsEmpty)
        {
            return value;
        }
        Check.AtLeast(source, KeysEndSize);
        uint keysEnd = BinaryPrimitives.ReadUInt32LittleEndian(source);
        if (keysEnd <= KeysEndSize || keysEnd > (uint)source.Length)
        {
            throw new PacketException(PacketError.InvalidMap);
        }
        List<TKey> keys = [];
        Elements.ReadList<TKey, TKeyCodec>(source[KeysEndSize..(int)keysEnd], keys, levels);
        TValue[] values = new TValue[keys.Count];
        Elements.ReadArray<TValue, TValueCodec>(source[(int)keysEnd..], values, levels);
        if (!Elements.IsStrictlyIncreasing<TKey, TKeyCodec>(CollectionsMarshal.AsSpan(keys)))
        {
            throw new PacketException(PacketError.InvalidMap);
        }
        for (int index = 0; index < keys.Count; index++)
        {
            value.Add(keys[index], values[index]);
        }
        return value;
    }

    /// <inheritdoc/>
    public static int Compare(SortedDictionary<TKey, TValue> x, SortedDictionary<TKey, TValue> y)
    {
        Entries left = Ordered(x);
        Entries right = Ordered(y);
        try
        {
            int count = Math.Min(x.Count, y.Count);
            for (int index = 0; index < count; index++)
            {
                int order = TKeyCodec.Compare(left.Keys[index], right.Keys[index]);
                if (order == 0)
                {
                    order = TValueCodec.Compare(left.Values[index], right.Values[index]);
                }
                if (order != 0)
                {
                    return order;
                }
            }
            return x.Count.CompareTo(y.Count);
        }
        finally
        {
            left.Return();
            right.Return();
        }
    }

    /// <inheritdoc/>
    public static bool AreEqual(SortedDictionary<TKey, TValue> x, SortedDictionary<TKey, TValue> y)
    {
        return x.Count == y.Count && Compare(x, y) == 0;
    }

    /// <inheritdoc/>
    public static int Hash(SortedDictionary<TKey, TValue> value)
    {
        Entries entries = Ordered(value);
        try
        {
            return HashCode.Combine(
                Elements.Hash<TKey, TKeyCodec>(entries.Keys),
                Elements.Hash<TValue, TValueCodec>(entries.Values));
        }
        finally
        {
            entries.Return();
        }
    }

    /// <inheritdoc/>
    public static void WriteJson(
        JsonWriter writer, SortedDictionary<TKey, TValue> value, int levels)
    {
        Entries entries = Ordered(value);
        try
        {
            if (TKeyCodec.IsTextKey)
            {
                WriteObject(writer, entries, levels);
            }
            else
            {
                WritePairs(writer, entries, levels);
            }
        }
        finally
        {
            entries.Return();
        }
    }

    /// <inheritdoc/>
    public static SortedDictionary<TKey, TValue> ReadJson(ref Utf8JsonReader reader, int levels)
    {
        SortedDictionary<TKey, TValue> value = Create();
        if (TKeyCodec.IsTextKey)
        {
            ReadObject(ref reader, value, levels);
        }
        else
        {
            ReadPairs(ref reader, value, levels);
        }
        return value;
    }

    /// <summary>
    /// Writes the JSON object of the <paramref name="entries"/>.
    /// </summary>
    private static void WriteObject(JsonWriter writer, Entries entries, int levels)
    {
        writer.StartObject();
        for (int index = 0; index < entries.Keys.Length; index++)
        {
            TKeyCodec.WriteKey(writer, entries.Keys[index]);
            TValueCodec.WriteJson(writer, entries.Values[index], levels);
        }
        writer.EndObject();
    }

    /// <summary>
    /// Writes the JSON list of the <paramref name="entries"/>, each a list of a key and a value.
    /// </summary>
    private static void WritePairs(JsonWriter writer, Entries entries, int levels)
    {
        writer.StartArray();
        for (int index = 0; index < entries.Keys.Length; index++)
        {
            writer.StartArray();
            TKeyCodec.WriteJson(writer, entries.Keys[index], levels);
            TValueCodec.WriteJson(writer, entries.Values[index], levels);
            writer.EndArray();
        }
        writer.EndArray();
    }

    /// <summary>
    /// Reads the JSON object of the entries into the <paramref name="target"/>.
    /// </summary>
    private static void ReadObject(
        ref Utf8JsonReader reader, SortedDictionary<TKey, TValue> target, int levels)
    {
        JsonRead.StartObject(ref reader);
        while (JsonRead.NextProperty(ref reader))
        {
            TKey key = TKeyCodec.ReadKey(JsonRead.Utf8(ref reader));
            JsonRead.Value(ref reader);
            Add(target, key, TValueCodec.ReadJson(ref reader, levels));
        }
    }

    /// <summary>
    /// Reads the JSON list of the entries into the <paramref name="target"/>.
    /// </summary>
    private static void ReadPairs(
        ref Utf8JsonReader reader, SortedDictionary<TKey, TValue> target, int levels)
    {
        JsonRead.StartArray(ref reader);
        while (JsonRead.NextElement(ref reader))
        {
            JsonRead.StartArray(ref reader);
            JsonRead.Value(ref reader);
            TKey key = TKeyCodec.ReadJson(ref reader, levels);
            JsonRead.Value(ref reader);
            TValue value = TValueCodec.ReadJson(ref reader, levels);
            if (JsonRead.NextElement(ref reader))
            {
                throw PacketException.Json("expected an entry of a key & a value");
            }
            Add(target, key, value);
        }
    }

    /// <summary>
    /// Adds the entry to the <paramref name="target"/>.
    /// </summary>
    /// <exception cref="PacketException">There is an entry with the key.</exception>
    private static void Add(SortedDictionary<TKey, TValue> target, TKey key, TValue value)
    {
        if (!target.TryAdd(key, value))
        {
            throw JsonRead.Repeated("key");
        }
    }

    /// <summary>
    /// Gets the entries of the <paramref name="map"/> in the order of the key codec.
    /// </summary>
    /// <remarks>
    /// The arrays of the entries are from the pool.
    /// </remarks>
    /// <exception cref="PacketException">Two keys are equal in the order of the codec.</exception>
    private static Entries Ordered(SortedDictionary<TKey, TValue> map)
    {
        Entries entries = new Entries(
            ArrayPool<TKey>.Shared.Rent(map.Count),
            ArrayPool<TValue>.Shared.Rent(map.Count),
            map.Count);
        int index = 0;
        foreach (KeyValuePair<TKey, TValue> entry in map)
        {
            entries.KeyArray[index] = entry.Key;
            entries.ValueArray[index] = entry.Value;
            index++;
        }
        Elements.Order<TKey, TValue, TKeyCodec>(entries.Keys, entries.Values);
        return entries;
    }

    /// <summary>
    /// The entries of a map, in arrays from the pool.
    /// </summary>
    private readonly struct Entries(TKey[] keys, TValue[] values, int count)
    {
        /// <summary>
        /// Gets the array of the keys, which can be longer than the count.
        /// </summary>
        public TKey[] KeyArray { get; } = keys;

        /// <summary>
        /// Gets the array of the values, which can be longer than the count.
        /// </summary>
        public TValue[] ValueArray { get; } = values;

        /// <summary>
        /// Gets the keys.
        /// </summary>
        public Span<TKey> Keys => KeyArray.AsSpan(0, count);

        /// <summary>
        /// Gets the values.
        /// </summary>
        public Span<TValue> Values => ValueArray.AsSpan(0, count);

        /// <summary>
        /// Returns the arrays to the pool.
        /// </summary>
        public void Return()
        {
            bool isKeyClear = RuntimeHelpers.IsReferenceOrContainsReferences<TKey>();
            bool isValueClear = RuntimeHelpers.IsReferenceOrContainsReferences<TValue>();
            ArrayPool<TKey>.Shared.Return(KeyArray, isKeyClear);
            ArrayPool<TValue>.Shared.Return(ValueArray, isValueClear);
        }
    }
}
