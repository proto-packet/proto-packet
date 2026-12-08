using System;
using System.Buffers;
using System.Collections.Generic;
using System.Runtime.CompilerServices;
using System.Runtime.InteropServices;
using System.Text.Json;

namespace ProtoPacket.Codecs;

/// <summary>
/// The codec of a set, of the elements of the <typeparamref name="TCodec"/>.
/// </summary>
/// <remarks>
/// <list type="bullet">
/// <item>A set is a list of its elements, strictly increasing in the order of their codec.</item>
/// <item>A set whose comparer has another order is sorted when it is written.</item>
/// <item>A decoded set has the order of the codec.</item>
/// </list>
/// </remarks>
public readonly struct SetCodec<T, TCodec> : ICodec<SortedSet<T>>
    where TCodec : ICodec<T>
{
    /// <inheritdoc/>
    public static int Size => Codec.VariableSize;

    /// <summary>
    /// Creates a new empty set with the order of the codec.
    /// </summary>
    public static SortedSet<T> Create()
    {
        return new SortedSet<T>(CodecComparer<T, TCodec>.Instance);
    }

    /// <inheritdoc/>
    public static void Write(ref PacketWriter writer, SortedSet<T> value, int levels)
    {
        T[] values = Ordered(value);
        try
        {
            Elements.WriteList<T, TCodec>(ref writer, values.AsSpan(0, value.Count), levels);
        }
        finally
        {
            Return(values);
        }
    }

    /// <inheritdoc/>
    public static SortedSet<T> Read(ReadOnlySpan<byte> source, int levels)
    {
        List<T> values = [];
        Elements.ReadList<T, TCodec>(source, values, levels);
        if (!Elements.IsStrictlyIncreasing<T, TCodec>(CollectionsMarshal.AsSpan(values)))
        {
            throw new PacketException(PacketError.InvalidSet);
        }
        return new SortedSet<T>(values, CodecComparer<T, TCodec>.Instance);
    }

    /// <inheritdoc/>
    public static int Compare(SortedSet<T> x, SortedSet<T> y)
    {
        T[] left = Ordered(x);
        T[] right = Ordered(y);
        try
        {
            return Elements.Compare<T, TCodec>(left.AsSpan(0, x.Count), right.AsSpan(0, y.Count));
        }
        finally
        {
            Return(left);
            Return(right);
        }
    }

    /// <inheritdoc/>
    public static bool AreEqual(SortedSet<T> x, SortedSet<T> y)
    {
        return x.Count == y.Count && Compare(x, y) == 0;
    }

    /// <inheritdoc/>
    public static int Hash(SortedSet<T> value)
    {
        T[] values = Ordered(value);
        try
        {
            return Elements.Hash<T, TCodec>(values.AsSpan(0, value.Count));
        }
        finally
        {
            Return(values);
        }
    }

    /// <inheritdoc/>
    public static void WriteJson(JsonWriter writer, SortedSet<T> value, int levels)
    {
        T[] values = Ordered(value);
        try
        {
            Elements.WriteJson<T, TCodec>(writer, values.AsSpan(0, value.Count), levels);
        }
        finally
        {
            Return(values);
        }
    }

    /// <inheritdoc/>
    public static SortedSet<T> ReadJson(ref Utf8JsonReader reader, int levels)
    {
        SortedSet<T> value = Create();
        JsonRead.StartArray(ref reader);
        while (JsonRead.NextElement(ref reader))
        {
            if (!value.Add(TCodec.ReadJson(ref reader, levels)))
            {
                throw JsonRead.Repeated("element");
            }
        }
        return value;
    }

    /// <summary>
    /// Gets the elements of the <paramref name="set"/> in the order of the codec.
    /// </summary>
    /// <remarks>
    /// The array of the elements is from the pool.
    /// </remarks>
    /// <exception cref="PacketException">Two elements are equal in the codec's order.</exception>
    private static T[] Ordered(SortedSet<T> set)
    {
        T[] values = ArrayPool<T>.Shared.Rent(set.Count);
        set.CopyTo(values);
        Elements.Order<T, TCodec>(values.AsSpan(0, set.Count), PacketError.InvalidSet);
        return values;
    }

    /// <summary>
    /// Returns the <paramref name="values"/> to the pool.
    /// </summary>
    private static void Return(T[] values)
    {
        ArrayPool<T>.Shared.Return(values, RuntimeHelpers.IsReferenceOrContainsReferences<T>());
    }
}
