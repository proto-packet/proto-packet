using System;
using System.Buffers;
using System.Collections.Generic;
using System.Runtime.CompilerServices;
using ProtoPacket.Codecs;

namespace ProtoPacket;

/// <summary>
/// The map of a builder, of keys of the <typeparamref name="TKeyCodec"/> and values of the <typeparamref name="TValueEncoder"/>.
/// </summary>
/// <remarks>
/// <list type="bullet">
/// <item>The entries are copied to arrays of the pool, and sorted by key unless they are in order.</item>
/// <item>A map of two equal keys can't be encoded.</item>
/// <item>The encoding is that of <see cref="MapCodec{TKey, TValue, TKeyCodec, TValueCodec}"/>.</item>
/// </list>
/// </remarks>
public readonly struct BuildMap<TKey, TKeyCodec, TValue, TValueEncoder>
    : IEncoder<BuildMap<TKey, TKeyCodec, TValue, TValueEncoder>>
    where TKeyCodec : ICodec<TKey>
    where TValueEncoder : IEncoder<TValue>
{
    private readonly BuildEntries<TKey, TValue>? _entries;

    /// <summary>
    /// Creates a new map of the <paramref name="entries"/>.
    /// </summary>
    private BuildMap(BuildEntries<TKey, TValue> entries)
    {
        _entries = entries;
    }

    /// <inheritdoc/>
    static int IEncoder<BuildMap<TKey, TKeyCodec, TValue, TValueEncoder>>.Size =>
        Codec.VariableSize;

    /// <summary>
    /// Creates a new map of the <paramref name="entries"/> of a collection.
    /// </summary>
    public static BuildMap<TKey, TKeyCodec, TValue, TValueEncoder> Of(
        IReadOnlyCollection<KeyValuePair<TKey, TValue>> entries)
    {
        return Map(entries, static entry => entry.Key, static entry => entry.Value);
    }

    /// <summary>
    /// Creates a new map of the <paramref name="items"/>, each mapped to an entry by the <paramref name="key"/> and the <paramref name="value"/>.
    /// </summary>
    public static BuildMap<TKey, TKeyCodec, TValue, TValueEncoder> Map<TSource>(
        IReadOnlyCollection<TSource> items, Func<TSource, TKey> key, Func<TSource, TValue> value)
    {
        return new BuildMap<TKey, TKeyCodec, TValue, TValueEncoder>(
            new MappedEntries<TSource, TKey, TValue>(items, key, value));
    }

    /// <inheritdoc/>
    static void IEncoder<BuildMap<TKey, TKeyCodec, TValue, TValueEncoder>>.Write(
        ref PacketWriter writer, BuildMap<TKey, TKeyCodec, TValue, TValueEncoder> value, int levels)
    {
        if (value._entries is null || value._entries.Count == 0)
        {
            return;
        }
        int capacity = value._entries.Count;
        TKey[] keys = ArrayPool<TKey>.Shared.Rent(capacity);
        TValue[] values = ArrayPool<TValue>.Shared.Rent(capacity);
        try
        {
            int count = value._entries.CopyTo(keys, values);
            Span<TKey> keySpan = keys.AsSpan(0, count);
            Span<TValue> valueSpan = values.AsSpan(0, count);
            Elements.Order<TKey, TValue, TKeyCodec>(keySpan, valueSpan);
            int start = writer.Position;
            writer.WriteZeros(4);
            Elements.WriteList<TKey, TKeyCodec>(ref writer, keySpan, levels);
            writer.SetU32(start, (uint)(writer.Position - start));
            Elements.WriteArray<TValue, TValueEncoder>(ref writer, valueSpan, levels);
        }
        finally
        {
            ArrayPool<TKey>.Shared.Return(keys, RuntimeHelpers.IsReferenceOrContainsReferences<TKey>());
            ArrayPool<TValue>.Shared.Return(
                values, RuntimeHelpers.IsReferenceOrContainsReferences<TValue>());
        }
    }
}

/// <summary>
/// The entries of a map of a builder, which are copied out when it is written.
/// </summary>
internal abstract class BuildEntries<TKey, TValue>
{
    /// <summary>
    /// Gets the number of entries.
    /// </summary>
    public abstract int Count { get; }

    /// <summary>
    /// Copies the keys and the values of the entries, which have room for them.
    /// </summary>
    /// <returns>The number of entries.</returns>
    public abstract int CopyTo(Span<TKey> keys, Span<TValue> values);
}

/// <summary>
/// The entries of a collection of the program, each mapped to a key and a value when it is copied.
/// </summary>
internal sealed class MappedEntries<TSource, TKey, TValue>(
    IReadOnlyCollection<TSource> items, Func<TSource, TKey> key, Func<TSource, TValue> value)
    : BuildEntries<TKey, TValue>
{
    /// <inheritdoc/>
    public override int Count => items.Count;

    /// <inheritdoc/>
    public override int CopyTo(Span<TKey> keys, Span<TValue> values)
    {
        int index = 0;
        foreach (TSource item in items)
        {
            keys[index] = key(item);
            values[index] = value(item);
            index++;
        }
        return index;
    }
}
