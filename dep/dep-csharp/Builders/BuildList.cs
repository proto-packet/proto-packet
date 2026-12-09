using System;
using System.Buffers;
using System.Collections.Generic;
using System.Runtime.CompilerServices;
using ProtoPacket.Codecs;

namespace ProtoPacket;

/// <summary>
/// The list of a builder, of elements of the <typeparamref name="TEncoder"/>, from the program's collection.
/// </summary>
/// <remarks>
/// <list type="bullet">
/// <item>The elements of memory are written as they are.</item>
/// <item>The elements of a collection are copied to an array of the pool, and mapped by a function if it has one.</item>
/// <item>The encoding is that of <see cref="ListCodec{T, TCodec}"/>.</item>
/// </list>
/// </remarks>
public readonly struct BuildList<T, TEncoder> : IEncoder<BuildList<T, TEncoder>>
    where TEncoder : IEncoder<T>
{
    private readonly ReadOnlyMemory<T> _values;
    private readonly BuildSource<T>? _source;

    /// <summary>
    /// Creates a new list of the elements of the <paramref name="source"/>.
    /// </summary>
    private BuildList(ReadOnlyMemory<T> values, BuildSource<T>? source)
    {
        _values = values;
        _source = source;
    }

    /// <inheritdoc/>
    static int IEncoder<BuildList<T, TEncoder>>.Size => Codec.VariableSize;

    /// <summary>
    /// Creates a new list of the <paramref name="values"/>.
    /// </summary>
    public static BuildList<T, TEncoder> Of(ReadOnlyMemory<T> values)
    {
        return new BuildList<T, TEncoder>(values, null);
    }

    /// <summary>
    /// Creates a new list of the <paramref name="values"/> of an array.
    /// </summary>
    public static BuildList<T, TEncoder> Of(T[] values)
    {
        return Of(new ReadOnlyMemory<T>(values));
    }

    /// <summary>
    /// Creates a new list of the <paramref name="values"/> of a collection.
    /// </summary>
    public static BuildList<T, TEncoder> Of(IReadOnlyCollection<T> values)
    {
        return new BuildList<T, TEncoder>(default, new CollectionSource<T>(values));
    }

    /// <summary>
    /// Creates a new list of the <paramref name="items"/>, each mapped to an element by the <paramref name="map"/>.
    /// </summary>
    public static BuildList<T, TEncoder> Map<TSource>(
        IReadOnlyCollection<TSource> items, Func<TSource, T> map)
    {
        return new BuildList<T, TEncoder>(default, new MappedSource<TSource, T>(items, map));
    }

    /// <summary>
    /// Encodes the list.
    /// </summary>
    public byte[] Encode()
    {
        return Packet.Encode<BuildList<T, TEncoder>, BuildList<T, TEncoder>>(this);
    }

    /// <inheritdoc/>
    static void IEncoder<BuildList<T, TEncoder>>.Write(
        ref PacketWriter writer, BuildList<T, TEncoder> value, int levels)
    {
        ReadOnlySpan<T> values = value.Values(out T[]? rented);
        try
        {
            Elements.WriteList<T, TEncoder>(ref writer, values, levels);
        }
        finally
        {
            Return(rented);
        }
    }

    /// <summary>
    /// Gets the elements, in an array of the pool if they aren't in memory.
    /// </summary>
    /// <remarks>
    /// An array of the pool is <paramref name="rented"/>, and goes back with <see cref="Return"/>.
    /// </remarks>
    internal ReadOnlySpan<T> Values(out T[]? rented)
    {
        rented = null;
        if (_source is null)
        {
            return _values.Span;
        }
        rented = ArrayPool<T>.Shared.Rent(_source.Count);
        try
        {
            return rented.AsSpan(0, _source.CopyTo(rented));
        }
        catch
        {
            Return(rented);
            throw;
        }
    }

    /// <summary>
    /// Copies the elements to a new array of the pool, which goes back with <see cref="Return"/>.
    /// </summary>
    internal T[] Copy(out int count)
    {
        ReadOnlySpan<T> values = Values(out T[]? rented);
        if (rented is not null)
        {
            count = values.Length;
            return rented;
        }
        T[] copy = ArrayPool<T>.Shared.Rent(values.Length);
        values.CopyTo(copy);
        count = values.Length;
        return copy;
    }

    /// <summary>
    /// Returns the <paramref name="rented"/> array to the pool, if there is one.
    /// </summary>
    internal static void Return(T[]? rented)
    {
        if (rented is not null)
        {
            ArrayPool<T>.Shared.Return(rented, RuntimeHelpers.IsReferenceOrContainsReferences<T>());
        }
    }
}
