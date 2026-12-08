using System;
using System.Buffers.Binary;
using System.Text.Json;

namespace ProtoPacket.Codecs;

/// <summary>
/// The codec of an <c>i128</c>, which is little-endian.
/// </summary>
/// <remarks>
/// In JSON, a value is the text of its number, so no reader takes it as a float.
/// </remarks>
public readonly struct I128Codec : ICodec<Int128>
{
    /// <inheritdoc/>
    public static int Size => 16;

    /// <inheritdoc/>
    public static bool IsPlain => BitConverter.IsLittleEndian;

    /// <inheritdoc/>
    public static bool IsTextKey => true;

    /// <inheritdoc/>
    public static void Write(ref PacketWriter writer, Int128 value, int levels)
    {
        writer.WriteU128((UInt128)value);
    }

    /// <inheritdoc/>
    public static Int128 Read(ReadOnlySpan<byte> source, int levels)
    {
        Check.Exact(source, 16);
        return BinaryPrimitives.ReadInt128LittleEndian(source);
    }

    /// <inheritdoc/>
    public static int Compare(Int128 x, Int128 y)
    {
        return x.CompareTo(y);
    }

    /// <inheritdoc/>
    public static bool AreEqual(Int128 x, Int128 y)
    {
        return x == y;
    }

    /// <inheritdoc/>
    public static int Hash(Int128 value)
    {
        return value.GetHashCode();
    }

    /// <inheritdoc/>
    public static void WriteJson(JsonWriter writer, Int128 value, int levels)
    {
        writer.Quoted(value);
    }

    /// <inheritdoc/>
    public static Int128 ReadJson(ref Utf8JsonReader reader, int levels)
    {
        return (Int128)JsonRead.LargeInteger(ref reader, Int128.MinValue, Int128.MaxValue);
    }

    /// <inheritdoc/>
    public static void WriteKey(JsonWriter writer, Int128 value)
    {
        writer.NameNumber(value);
    }

    /// <inheritdoc/>
    public static Int128 ReadKey(ReadOnlySpan<byte> key)
    {
        return (Int128)JsonRead.IntegerKey(key, Int128.MinValue, Int128.MaxValue);
    }
}
