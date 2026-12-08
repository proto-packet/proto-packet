using System;
using System.Buffers.Binary;
using System.Text.Json;

namespace ProtoPacket.Codecs;

/// <summary>
/// The codec of a <c>u32</c>, which is little-endian. In JSON, it is a number.
/// </summary>
public readonly struct U32Codec : ICodec<uint>
{
    /// <inheritdoc/>
    public static int Size => 4;

    /// <inheritdoc/>
    public static bool IsPlain => BitConverter.IsLittleEndian;

    /// <inheritdoc/>
    public static bool IsTextKey => true;

    /// <inheritdoc/>
    public static void Write(ref PacketWriter writer, uint value, int levels)
    {
        writer.WriteU32(value);
    }

    /// <inheritdoc/>
    public static uint Read(ReadOnlySpan<byte> source, int levels)
    {
        Check.Exact(source, 4);
        return BinaryPrimitives.ReadUInt32LittleEndian(source);
    }

    /// <inheritdoc/>
    public static int Compare(uint x, uint y)
    {
        return x.CompareTo(y);
    }

    /// <inheritdoc/>
    public static bool AreEqual(uint x, uint y)
    {
        return x == y;
    }

    /// <inheritdoc/>
    public static int Hash(uint value)
    {
        return value.GetHashCode();
    }

    /// <inheritdoc/>
    public static void WriteJson(JsonWriter writer, uint value, int levels)
    {
        writer.Number(value);
    }

    /// <inheritdoc/>
    public static uint ReadJson(ref Utf8JsonReader reader, int levels)
    {
        return (uint)JsonRead.SmallInteger(ref reader, uint.MinValue, uint.MaxValue);
    }

    /// <inheritdoc/>
    public static void WriteKey(JsonWriter writer, uint value)
    {
        writer.NameNumber(value);
    }

    /// <inheritdoc/>
    public static uint ReadKey(ReadOnlySpan<byte> key)
    {
        return (uint)JsonRead.SmallIntegerKey(key, uint.MinValue, uint.MaxValue);
    }
}
