using System;
using System.Text.Json;

namespace ProtoPacket.Codecs;

/// <summary>
/// The codec of a <c>i8</c>, which is its byte. In JSON, it is a number.
/// </summary>
public readonly struct I8Codec : ICodec<sbyte>
{
    /// <inheritdoc/>
    public static int Size => 1;

    /// <inheritdoc/>
    public static bool IsPlain => true;

    /// <inheritdoc/>
    public static bool IsTextKey => true;

    /// <inheritdoc/>
    public static void Write(ref PacketWriter writer, sbyte value, int levels)
    {
        writer.WriteByte((byte)value);
    }

    /// <inheritdoc/>
    public static sbyte Read(ReadOnlySpan<byte> source, int levels)
    {
        Check.Exact(source, 1);
        return (sbyte)source[0];
    }

    /// <inheritdoc/>
    public static int Compare(sbyte x, sbyte y)
    {
        return x.CompareTo(y);
    }

    /// <inheritdoc/>
    public static bool AreEqual(sbyte x, sbyte y)
    {
        return x == y;
    }

    /// <inheritdoc/>
    public static int Hash(sbyte value)
    {
        return value.GetHashCode();
    }

    /// <inheritdoc/>
    public static void WriteJson(JsonWriter writer, sbyte value, int levels)
    {
        writer.Number(value);
    }

    /// <inheritdoc/>
    public static sbyte ReadJson(ref Utf8JsonReader reader, int levels)
    {
        return (sbyte)JsonRead.SmallInteger(ref reader, sbyte.MinValue, sbyte.MaxValue);
    }

    /// <inheritdoc/>
    public static void WriteKey(JsonWriter writer, sbyte value)
    {
        writer.NameNumber(value);
    }

    /// <inheritdoc/>
    public static sbyte ReadKey(ReadOnlySpan<byte> key)
    {
        return (sbyte)JsonRead.SmallIntegerKey(key, sbyte.MinValue, sbyte.MaxValue);
    }
}
