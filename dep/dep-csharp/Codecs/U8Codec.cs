using System;
using System.Text.Json;

namespace ProtoPacket.Codecs;

/// <summary>
/// The codec of a <c>u8</c>, which is its byte. In JSON, it is a number.
/// </summary>
public readonly struct U8Codec : ICodec<byte>
{
    /// <inheritdoc/>
    public static int Size => 1;

    /// <inheritdoc/>
    public static bool IsPlain => true;

    /// <inheritdoc/>
    public static bool IsTextKey => true;

    /// <inheritdoc/>
    public static void Write(ref PacketWriter writer, byte value, int levels)
    {
        writer.WriteByte(value);
    }

    /// <inheritdoc/>
    public static byte Read(ReadOnlySpan<byte> source, int levels)
    {
        Check.Exact(source, 1);
        return source[0];
    }

    /// <inheritdoc/>
    public static int Compare(byte x, byte y)
    {
        return x.CompareTo(y);
    }

    /// <inheritdoc/>
    public static bool AreEqual(byte x, byte y)
    {
        return x == y;
    }

    /// <inheritdoc/>
    public static int Hash(byte value)
    {
        return value.GetHashCode();
    }

    /// <inheritdoc/>
    public static void WriteJson(JsonWriter writer, byte value, int levels)
    {
        writer.Number(value);
    }

    /// <inheritdoc/>
    public static byte ReadJson(ref Utf8JsonReader reader, int levels)
    {
        return (byte)JsonRead.SmallInteger(ref reader, byte.MinValue, byte.MaxValue);
    }

    /// <inheritdoc/>
    public static void WriteKey(JsonWriter writer, byte value)
    {
        writer.NameNumber(value);
    }

    /// <inheritdoc/>
    public static byte ReadKey(ReadOnlySpan<byte> key)
    {
        return (byte)JsonRead.SmallIntegerKey(key, byte.MinValue, byte.MaxValue);
    }
}
