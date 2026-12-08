using System;
using System.Buffers.Binary;
using System.Text.Json;

namespace ProtoPacket.Codecs;

/// <summary>
/// The codec of an <c>i64</c>, which is little-endian.
/// </summary>
/// <remarks>
/// In JSON, a value is the text of its number, so no reader takes it as a float.
/// </remarks>
public readonly struct I64Codec : ICodec<long>
{
    /// <inheritdoc/>
    public static int Size => 8;

    /// <inheritdoc/>
    public static bool IsPlain => BitConverter.IsLittleEndian;

    /// <inheritdoc/>
    public static bool IsTextKey => true;

    /// <inheritdoc/>
    public static void Write(ref PacketWriter writer, long value, int levels)
    {
        writer.WriteU64((ulong)value);
    }

    /// <inheritdoc/>
    public static long Read(ReadOnlySpan<byte> source, int levels)
    {
        Check.Exact(source, 8);
        return BinaryPrimitives.ReadInt64LittleEndian(source);
    }

    /// <inheritdoc/>
    public static int Compare(long x, long y)
    {
        return x.CompareTo(y);
    }

    /// <inheritdoc/>
    public static bool AreEqual(long x, long y)
    {
        return x == y;
    }

    /// <inheritdoc/>
    public static int Hash(long value)
    {
        return value.GetHashCode();
    }

    /// <inheritdoc/>
    public static void WriteJson(JsonWriter writer, long value, int levels)
    {
        writer.Quoted(value);
    }

    /// <inheritdoc/>
    public static long ReadJson(ref Utf8JsonReader reader, int levels)
    {
        return (long)JsonRead.LargeInteger(ref reader, long.MinValue, long.MaxValue);
    }

    /// <inheritdoc/>
    public static void WriteKey(JsonWriter writer, long value)
    {
        writer.NameNumber(value);
    }

    /// <inheritdoc/>
    public static long ReadKey(ReadOnlySpan<byte> key)
    {
        return (long)JsonRead.IntegerKey(key, long.MinValue, long.MaxValue);
    }
}
