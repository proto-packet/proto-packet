using System;
using System.Collections.Generic;
using System.Runtime.InteropServices;
using System.Text.Json;

namespace ProtoPacket.Codecs;

/// <summary>
/// The codec of a list, of the elements of the <typeparamref name="TCodec"/>.
/// </summary>
/// <remarks>
/// A list without elements is no bytes. (see <see cref="Elements"/>)
/// </remarks>
public readonly struct ListCodec<T, TCodec> : ICodec<List<T>>
    where TCodec : ICodec<T>
{
    /// <inheritdoc/>
    public static int Size => Codec.VariableSize;

    /// <inheritdoc/>
    public static void Write(ref PacketWriter writer, List<T> value, int levels)
    {
        Elements.WriteList<T, TCodec>(ref writer, CollectionsMarshal.AsSpan(value), levels);
    }

    /// <inheritdoc/>
    public static List<T> Read(ReadOnlySpan<byte> source, int levels)
    {
        List<T> value = [];
        Elements.ReadList<T, TCodec>(source, value, levels);
        return value;
    }

    /// <inheritdoc/>
    public static int Compare(List<T> x, List<T> y)
    {
        return Elements.Compare<T, TCodec>(
            CollectionsMarshal.AsSpan(x), CollectionsMarshal.AsSpan(y));
    }

    /// <inheritdoc/>
    public static bool AreEqual(List<T> x, List<T> y)
    {
        return Elements.AreEqual<T, TCodec>(
            CollectionsMarshal.AsSpan(x), CollectionsMarshal.AsSpan(y));
    }

    /// <inheritdoc/>
    public static int Hash(List<T> value)
    {
        return Elements.Hash<T, TCodec>(CollectionsMarshal.AsSpan(value));
    }

    /// <inheritdoc/>
    public static void WriteJson(JsonWriter writer, List<T> value, int levels)
    {
        Elements.WriteJson<T, TCodec>(writer, CollectionsMarshal.AsSpan(value), levels);
    }

    /// <inheritdoc/>
    public static List<T> ReadJson(ref Utf8JsonReader reader, int levels)
    {
        List<T> value = [];
        Elements.ReadJson<T, TCodec>(ref reader, value, levels);
        return value;
    }
}
