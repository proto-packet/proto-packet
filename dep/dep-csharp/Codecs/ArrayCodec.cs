using System;
using System.Collections.Generic;
using System.Text.Json;

namespace ProtoPacket.Codecs;

/// <summary>
/// The codec of an array of a fixed length, of the elements of the <typeparamref name="TCodec"/>.
/// </summary>
/// <remarks>
/// An array of another length can't be encoded. (see <see cref="Elements"/>)
/// </remarks>
public readonly struct ArrayCodec<T, TCodec, TLength> : ICodec<T[]>
    where TCodec : ICodec<T>
    where TLength : IArrayLength
{
    /// <inheritdoc/>
    public static int Size
    {
        get
        {
            if (TCodec.IsBit)
            {
                return (TLength.Length + 7) / 8;
            }
            return TCodec.Size < 0 ? Codec.VariableSize : TCodec.Size * TLength.Length;
        }
    }

    /// <inheritdoc/>
    public static void Write(ref PacketWriter writer, T[] value, int levels)
    {
        CheckLength(value.Length);
        Elements.WriteArray<T, TCodec>(ref writer, value, levels);
    }

    /// <inheritdoc/>
    public static T[] Read(ReadOnlySpan<byte> source, int levels)
    {
        int count = TLength.Length;
        if (TCodec.IsBit)
        {
            Check.Exact(source, (int)(((long)count + 7) / 8));
        }
        else if (TCodec.Size >= 0)
        {
            Check.Exact(source, (int)Math.Min((long)TCodec.Size * count, int.MaxValue));
        }
        else if (count == 0)
        {
            Check.Exact(source, 0);
        }
        else
        {
            Ends.Validate(source, count);
        }
        T[] value = new T[count];
        Elements.ReadArray<T, TCodec>(source, value, levels);
        return value;
    }

    /// <inheritdoc/>
    public static int Compare(T[] x, T[] y)
    {
        return Elements.Compare<T, TCodec>(x, y);
    }

    /// <inheritdoc/>
    public static bool AreEqual(T[] x, T[] y)
    {
        return Elements.AreEqual<T, TCodec>(x, y);
    }

    /// <inheritdoc/>
    public static int Hash(T[] value)
    {
        return Elements.Hash<T, TCodec>(value);
    }

    /// <inheritdoc/>
    public static void WriteJson(JsonWriter writer, T[] value, int levels)
    {
        CheckLength(value.Length);
        Elements.WriteJson<T, TCodec>(writer, value, levels);
    }

    /// <inheritdoc/>
    public static T[] ReadJson(ref Utf8JsonReader reader, int levels)
    {
        JsonRead.StartArray(ref reader);
        int expected = TLength.Length;
        List<T> value = new List<T>(Math.Min(expected, 16));
        while (JsonRead.NextElement(ref reader))
        {
            if (value.Count >= expected)
            {
                throw PacketException.Json(
                    $"expected an array of {expected} elements, got more");
            }
            value.Add(TCodec.ReadJson(ref reader, levels));
        }
        if (value.Count != expected)
        {
            throw PacketException.Json(
                $"expected an array of {expected} elements, got {value.Count}");
        }
        return value.ToArray();
    }

    /// <summary>
    /// Checks the <paramref name="length"/> of an array is the length of the type.
    /// </summary>
    private static void CheckLength(int length)
    {
        if (length != TLength.Length)
        {
            throw new PacketException(
                PacketError.InvalidArray,
                $"expected an array of {TLength.Length} elements, got {length}");
        }
    }
}
