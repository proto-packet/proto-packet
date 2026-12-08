using System;
using System.Buffers.Binary;
using System.Text.Json;

namespace ProtoPacket.Codecs;

/// <summary>
/// The codec of a <c>u64</c>, which is little-endian.
/// </summary>
/// <remarks>
/// In JSON, a value is the text of its number, so no reader takes it as a float.
/// </remarks>
public readonly struct U64Codec : ICodec<ulong>
{
    /// <inheritdoc/>
    public static int Size => 8;

    /// <inheritdoc/>
    public static bool IsPlain => BitConverter.IsLittleEndian;

    /// <inheritdoc/>
    public static bool IsTextKey => true;

    /// <inheritdoc/>
    public static void Write(ref PacketWriter writer, ulong value, int levels)
    {
        writer.WriteU64(value);
    }

    /// <inheritdoc/>
    public static ulong Read(ReadOnlySpan<byte> source, int levels)
    {
        Check.Exact(source, 8);
        return BinaryPrimitives.ReadUInt64LittleEndian(source);
    }

    /// <inheritdoc/>
    public static int Compare(ulong x, ulong y)
    {
        return x.CompareTo(y);
    }

    /// <inheritdoc/>
    public static bool AreEqual(ulong x, ulong y)
    {
        return x == y;
    }

    /// <inheritdoc/>
    public static int Hash(ulong value)
    {
        return value.GetHashCode();
    }

    /// <inheritdoc/>
    public static void WriteJson(JsonWriter writer, ulong value, int levels)
    {
        writer.Quoted(value);
    }

    /// <inheritdoc/>
    public static ulong ReadJson(ref Utf8JsonReader reader, int levels)
    {
        return (ulong)JsonRead.LargeInteger(ref reader, ulong.MinValue, ulong.MaxValue);
    }

    /// <inheritdoc/>
    public static void WriteKey(JsonWriter writer, ulong value)
    {
        writer.NameNumber(value);
    }

    /// <inheritdoc/>
    public static ulong ReadKey(ReadOnlySpan<byte> key)
    {
        return (ulong)JsonRead.IntegerKey(key, ulong.MinValue, ulong.MaxValue);
    }
}
