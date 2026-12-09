using System;
using System.Collections.Generic;
using ProtoPacket.Codecs;

namespace ProtoPacket;

/// <summary>
/// The array of a builder, of elements of the <typeparamref name="TEncoder"/>, from the program's collection.
/// </summary>
/// <remarks>
/// <list type="bullet">
/// <item>The elements are held like those of a <see cref="BuildList{T, TEncoder}"/>.</item>
/// <item>An array of another length can't be encoded.</item>
/// <item>The encoding is that of <see cref="ArrayCodec{T, TCodec, TLength}"/>.</item>
/// </list>
/// </remarks>
public readonly struct BuildArray<T, TEncoder, TLength> : IEncoder<BuildArray<T, TEncoder, TLength>>
    where TEncoder : IEncoder<T>
    where TLength : IArrayLength
{
    private readonly BuildList<T, TEncoder> _elements;

    /// <summary>
    /// Creates a new array of the <paramref name="elements"/>.
    /// </summary>
    private BuildArray(BuildList<T, TEncoder> elements)
    {
        _elements = elements;
    }

    /// <inheritdoc/>
    static int IEncoder<BuildArray<T, TEncoder, TLength>>.Size
    {
        get
        {
            if (TEncoder.IsBit)
            {
                return (TLength.Length + 7) / 8;
            }
            return TEncoder.Size < 0 ? Codec.VariableSize : TEncoder.Size * TLength.Length;
        }
    }

    /// <summary>
    /// Creates a new array of the <paramref name="values"/>.
    /// </summary>
    public static BuildArray<T, TEncoder, TLength> Of(ReadOnlyMemory<T> values)
    {
        return new BuildArray<T, TEncoder, TLength>(BuildList<T, TEncoder>.Of(values));
    }

    /// <summary>
    /// Creates a new array of the <paramref name="values"/> of an array.
    /// </summary>
    public static BuildArray<T, TEncoder, TLength> Of(T[] values)
    {
        return Of(new ReadOnlyMemory<T>(values));
    }

    /// <summary>
    /// Creates a new array of the <paramref name="values"/> of a collection.
    /// </summary>
    public static BuildArray<T, TEncoder, TLength> Of(IReadOnlyCollection<T> values)
    {
        return new BuildArray<T, TEncoder, TLength>(BuildList<T, TEncoder>.Of(values));
    }

    /// <summary>
    /// Creates a new array of the <paramref name="items"/>, each mapped to an element by the <paramref name="map"/>.
    /// </summary>
    public static BuildArray<T, TEncoder, TLength> Map<TSource>(
        IReadOnlyCollection<TSource> items, Func<TSource, T> map)
    {
        return new BuildArray<T, TEncoder, TLength>(BuildList<T, TEncoder>.Map(items, map));
    }

    /// <inheritdoc/>
    static void IEncoder<BuildArray<T, TEncoder, TLength>>.Write(
        ref PacketWriter writer, BuildArray<T, TEncoder, TLength> value, int levels)
    {
        ReadOnlySpan<T> values = value._elements.Values(out T[]? rented);
        try
        {
            if (values.Length != TLength.Length)
            {
                throw new PacketException(
                    PacketError.InvalidArray,
                    $"expected an array of {TLength.Length} elements, got {values.Length}");
            }
            Elements.WriteArray<T, TEncoder>(ref writer, values, levels);
        }
        finally
        {
            BuildList<T, TEncoder>.Return(rented);
        }
    }
}
