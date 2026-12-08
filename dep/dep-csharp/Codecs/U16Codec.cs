using System;
using System.Buffers.Binary;
using System.Text.Json;

namespace ProtoPacket.Codecs;

/// <summary>
/// The codec of a <c>u16</c>, which is little-endian. In JSON, it is a number.
/// </summary>
public readonly struct U16Codec : ICodec<ushort>
{
    /// <inheritdoc/>
    public static int Size => 2;

    /// <inheritdoc/>
    public static bool IsPlain => BitConverter.IsLittleEndian;

    /// <inheritdoc/>
    public static bool IsTextKey => true;

    /// <inheritdoc/>
    public static void Write(ref PacketWriter writer, ushort value, int levels)
    {
        writer.WriteU16(value);
    }

    /// <inheritdoc/>
    public static ushort Read(ReadOnlySpan<byte> source, int levels)
    {
        Check.Exact(source, 2);
        return BinaryPrimitives.ReadUInt16LittleEndian(source);
    }

    /// <inheritdoc/>
    public static int Compare(ushort x, ushort y)
    {
        return x.CompareTo(y);
    }

    /// <inheritdoc/>
    public static bool AreEqual(ushort x, ushort y)
    {
        return x == y;
    }

    /// <inheritdoc/>
    public static int Hash(ushort value)
    {
        return value.GetHashCode();
    }

    /// <inheritdoc/>
    public static void WriteJson(JsonWriter writer, ushort value, int levels)
    {
        writer.Number(value);
    }

    /// <inheritdoc/>
    public static ushort ReadJson(ref Utf8JsonReader reader, int levels)
    {
        return (ushort)JsonRead.SmallInteger(ref reader, ushort.MinValue, ushort.MaxValue);
    }

    /// <inheritdoc/>
    public static void WriteKey(JsonWriter writer, ushort value)
    {
        writer.NameNumber(value);
    }

    /// <inheritdoc/>
    public static ushort ReadKey(ReadOnlySpan<byte> key)
    {
        return (ushort)JsonRead.SmallIntegerKey(key, ushort.MinValue, ushort.MaxValue);
    }
}
