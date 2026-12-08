using System;
using System.Buffers.Binary;
using System.Text.Json;

namespace ProtoPacket.Codecs;

/// <summary>
/// The codec of a <c>i16</c>, which is little-endian. In JSON, it is a number.
/// </summary>
public readonly struct I16Codec : ICodec<short>
{
    /// <inheritdoc/>
    public static int Size => 2;

    /// <inheritdoc/>
    public static bool IsPlain => BitConverter.IsLittleEndian;

    /// <inheritdoc/>
    public static bool IsTextKey => true;

    /// <inheritdoc/>
    public static void Write(ref PacketWriter writer, short value, int levels)
    {
        writer.WriteU16((ushort)value);
    }

    /// <inheritdoc/>
    public static short Read(ReadOnlySpan<byte> source, int levels)
    {
        Check.Exact(source, 2);
        return BinaryPrimitives.ReadInt16LittleEndian(source);
    }

    /// <inheritdoc/>
    public static int Compare(short x, short y)
    {
        return x.CompareTo(y);
    }

    /// <inheritdoc/>
    public static bool AreEqual(short x, short y)
    {
        return x == y;
    }

    /// <inheritdoc/>
    public static int Hash(short value)
    {
        return value.GetHashCode();
    }

    /// <inheritdoc/>
    public static void WriteJson(JsonWriter writer, short value, int levels)
    {
        writer.Number(value);
    }

    /// <inheritdoc/>
    public static short ReadJson(ref Utf8JsonReader reader, int levels)
    {
        return (short)JsonRead.SmallInteger(ref reader, short.MinValue, short.MaxValue);
    }

    /// <inheritdoc/>
    public static void WriteKey(JsonWriter writer, short value)
    {
        writer.NameNumber(value);
    }

    /// <inheritdoc/>
    public static short ReadKey(ReadOnlySpan<byte> key)
    {
        return (short)JsonRead.SmallIntegerKey(key, short.MinValue, short.MaxValue);
    }
}
