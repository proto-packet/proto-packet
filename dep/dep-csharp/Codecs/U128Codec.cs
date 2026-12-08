using System;
using System.Buffers.Binary;
using System.Text.Json;

namespace ProtoPacket.Codecs;

/// <summary>
/// The codec of a <c>u128</c>, which is little-endian.
/// </summary>
/// <remarks>
/// In JSON, a value is the text of its number, so no reader takes it as a float.
/// </remarks>
public readonly struct U128Codec : ICodec<UInt128>
{
    /// <inheritdoc/>
    public static int Size => 16;

    /// <inheritdoc/>
    public static bool IsPlain => BitConverter.IsLittleEndian;

    /// <inheritdoc/>
    public static bool IsTextKey => true;

    /// <inheritdoc/>
    public static void Write(ref PacketWriter writer, UInt128 value, int levels)
    {
        writer.WriteU128(value);
    }

    /// <inheritdoc/>
    public static UInt128 Read(ReadOnlySpan<byte> source, int levels)
    {
        Check.Exact(source, 16);
        return BinaryPrimitives.ReadUInt128LittleEndian(source);
    }

    /// <inheritdoc/>
    public static int Compare(UInt128 x, UInt128 y)
    {
        return x.CompareTo(y);
    }

    /// <inheritdoc/>
    public static bool AreEqual(UInt128 x, UInt128 y)
    {
        return x == y;
    }

    /// <inheritdoc/>
    public static int Hash(UInt128 value)
    {
        return value.GetHashCode();
    }

    /// <inheritdoc/>
    public static void WriteJson(JsonWriter writer, UInt128 value, int levels)
    {
        writer.Quoted(value);
    }

    /// <inheritdoc/>
    public static UInt128 ReadJson(ref Utf8JsonReader reader, int levels)
    {
        return JsonRead.U128(ref reader);
    }

    /// <inheritdoc/>
    public static void WriteKey(JsonWriter writer, UInt128 value)
    {
        writer.NameNumber(value);
    }

    /// <inheritdoc/>
    public static UInt128 ReadKey(ReadOnlySpan<byte> key)
    {
        return JsonRead.U128Key(key);
    }
}
