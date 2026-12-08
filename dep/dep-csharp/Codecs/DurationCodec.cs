using System;
using System.Buffers.Binary;
using System.Text.Json;

namespace ProtoPacket.Codecs;

/// <summary>
/// The codec of a <c>duration</c>, which is the little-endian <c>i64</c> of its nanoseconds.
/// </summary>
/// <remarks>
/// In JSON, a value is the text of its number, like an <c>i64</c>.
/// </remarks>
public readonly struct DurationCodec : ICodec<Duration>
{
    /// <inheritdoc/>
    public static int Size => 8;

    /// <inheritdoc/>
    public static bool IsPlain => BitConverter.IsLittleEndian;

    /// <inheritdoc/>
    public static bool IsTextKey => true;

    /// <inheritdoc/>
    public static void Write(ref PacketWriter writer, Duration value, int levels)
    {
        writer.WriteU64((ulong)value.Nanoseconds);
    }

    /// <inheritdoc/>
    public static Duration Read(ReadOnlySpan<byte> source, int levels)
    {
        Check.Exact(source, 8);
        return new Duration(BinaryPrimitives.ReadInt64LittleEndian(source));
    }

    /// <inheritdoc/>
    public static int Compare(Duration x, Duration y)
    {
        return x.CompareTo(y);
    }

    /// <inheritdoc/>
    public static bool AreEqual(Duration x, Duration y)
    {
        return x == y;
    }

    /// <inheritdoc/>
    public static int Hash(Duration value)
    {
        return value.GetHashCode();
    }

    /// <inheritdoc/>
    public static void WriteJson(JsonWriter writer, Duration value, int levels)
    {
        writer.Quoted(value.Nanoseconds);
    }

    /// <inheritdoc/>
    public static Duration ReadJson(ref Utf8JsonReader reader, int levels)
    {
        return new Duration((long)JsonRead.LargeInteger(ref reader, long.MinValue, long.MaxValue));
    }

    /// <inheritdoc/>
    public static void WriteKey(JsonWriter writer, Duration value)
    {
        writer.NameNumber(value.Nanoseconds);
    }

    /// <inheritdoc/>
    public static Duration ReadKey(ReadOnlySpan<byte> key)
    {
        return new Duration((long)JsonRead.IntegerKey(key, long.MinValue, long.MaxValue));
    }
}
