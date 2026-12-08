using System;
using System.Buffers.Binary;
using System.Text.Json;

namespace ProtoPacket.Codecs;

/// <summary>
/// The codec of a <c>millitime</c>: the little-endian <c>i64</c> of its milliseconds since 1970.
/// </summary>
/// <remarks>
/// In JSON, a value is the text of its number, like an <c>i64</c>.
/// </remarks>
public readonly struct MillitimeCodec : ICodec<Millitime>
{
    /// <inheritdoc/>
    public static int Size => 8;

    /// <inheritdoc/>
    public static bool IsPlain => BitConverter.IsLittleEndian;

    /// <inheritdoc/>
    public static bool IsTextKey => true;

    /// <inheritdoc/>
    public static void Write(ref PacketWriter writer, Millitime value, int levels)
    {
        writer.WriteU64((ulong)value.Milliseconds);
    }

    /// <inheritdoc/>
    public static Millitime Read(ReadOnlySpan<byte> source, int levels)
    {
        Check.Exact(source, 8);
        return new Millitime(BinaryPrimitives.ReadInt64LittleEndian(source));
    }

    /// <inheritdoc/>
    public static int Compare(Millitime x, Millitime y)
    {
        return x.CompareTo(y);
    }

    /// <inheritdoc/>
    public static bool AreEqual(Millitime x, Millitime y)
    {
        return x == y;
    }

    /// <inheritdoc/>
    public static int Hash(Millitime value)
    {
        return value.GetHashCode();
    }

    /// <inheritdoc/>
    public static void WriteJson(JsonWriter writer, Millitime value, int levels)
    {
        writer.Quoted(value.Milliseconds);
    }

    /// <inheritdoc/>
    public static Millitime ReadJson(ref Utf8JsonReader reader, int levels)
    {
        return new Millitime((long)JsonRead.LargeInteger(ref reader, long.MinValue, long.MaxValue));
    }

    /// <inheritdoc/>
    public static void WriteKey(JsonWriter writer, Millitime value)
    {
        writer.NameNumber(value.Milliseconds);
    }

    /// <inheritdoc/>
    public static Millitime ReadKey(ReadOnlySpan<byte> key)
    {
        return new Millitime((long)JsonRead.IntegerKey(key, long.MinValue, long.MaxValue));
    }
}
