using System;
using System.Collections.Generic;
using ProtoPacket.Codecs;

namespace ProtoPacket;

/// <summary>
/// The set of a builder, of elements of the <typeparamref name="TCodec"/>, from the program's collection.
/// </summary>
/// <remarks>
/// <list type="bullet">
/// <item>The elements are copied to an array of the pool, and sorted unless they are in order.</item>
/// <item>A set of two equal elements can't be encoded.</item>
/// <item>The encoding is that of <see cref="SetCodec{T, TCodec}"/>.</item>
/// </list>
/// </remarks>
public readonly struct BuildSet<T, TCodec> : IEncoder<BuildSet<T, TCodec>>
    where TCodec : ICodec<T>
{
    private readonly BuildList<T, TCodec> _elements;

    /// <summary>
    /// Creates a new set of the <paramref name="elements"/>.
    /// </summary>
    private BuildSet(BuildList<T, TCodec> elements)
    {
        _elements = elements;
    }

    /// <inheritdoc/>
    static int IEncoder<BuildSet<T, TCodec>>.Size => Codec.VariableSize;

    /// <summary>
    /// Creates a new set of the <paramref name="values"/>.
    /// </summary>
    public static BuildSet<T, TCodec> Of(ReadOnlyMemory<T> values)
    {
        return new BuildSet<T, TCodec>(BuildList<T, TCodec>.Of(values));
    }

    /// <summary>
    /// Creates a new set of the <paramref name="values"/> of an array.
    /// </summary>
    public static BuildSet<T, TCodec> Of(T[] values)
    {
        return Of(new ReadOnlyMemory<T>(values));
    }

    /// <summary>
    /// Creates a new set of the <paramref name="values"/> of a collection.
    /// </summary>
    public static BuildSet<T, TCodec> Of(IReadOnlyCollection<T> values)
    {
        return new BuildSet<T, TCodec>(BuildList<T, TCodec>.Of(values));
    }

    /// <summary>
    /// Creates a new set of the <paramref name="items"/>, each mapped to an element by the <paramref name="map"/>.
    /// </summary>
    public static BuildSet<T, TCodec> Map<TSource>(
        IReadOnlyCollection<TSource> items, Func<TSource, T> map)
    {
        return new BuildSet<T, TCodec>(BuildList<T, TCodec>.Map(items, map));
    }

    /// <inheritdoc/>
    static void IEncoder<BuildSet<T, TCodec>>.Write(
        ref PacketWriter writer, BuildSet<T, TCodec> value, int levels)
    {
        T[] values = value._elements.Copy(out int count);
        try
        {
            Elements.Order<T, TCodec>(values.AsSpan(0, count), PacketError.InvalidSet);
            Elements.WriteList<T, TCodec>(ref writer, values.AsSpan(0, count), levels);
        }
        finally
        {
            BuildList<T, TCodec>.Return(values);
        }
    }
}
