using System;
using System.Buffers.Binary;
using System.Text.Json;

namespace ProtoPacket.Codecs;

/// <summary>
/// The codec of a <c>microtime</c>: the little-endian <c>i64</c> of its microseconds since 1970.
/// </summary>
/// <remarks>
/// In JSON, a value is the text of its number, like an <c>i64</c>.
/// </remarks>
public readonly struct MicrotimeCodec : ICodec<Microtime>
{
    /// <inheritdoc/>
    public static int Size => 8;

    /// <inheritdoc/>
    public static bool IsPlain => BitConverter.IsLittleEndian;

    /// <inheritdoc/>
    public static bool IsTextKey => true;

    /// <inheritdoc/>
    public static void Write(ref PacketWriter writer, Microtime value, int levels)
    {
        writer.WriteU64((ulong)value.Microseconds);
    }

    /// <inheritdoc/>
    public static Microtime Read(ReadOnlySpan<byte> source, int levels)
    {
        Check.Exact(source, 8);
        return new Microtime(BinaryPrimitives.ReadInt64LittleEndian(source));
    }

    /// <inheritdoc/>
    public static int Compare(Microtime x, Microtime y)
    {
        return x.CompareTo(y);
    }

    /// <inheritdoc/>
    public static bool AreEqual(Microtime x, Microtime y)
    {
        return x == y;
    }

    /// <inheritdoc/>
    public static int Hash(Microtime value)
    {
        return value.GetHashCode();
    }

    /// <inheritdoc/>
    public static void WriteJson(JsonWriter writer, Microtime value, int levels)
    {
        writer.Quoted(value.Microseconds);
    }

    /// <inheritdoc/>
    public static Microtime ReadJson(ref Utf8JsonReader reader, int levels)
    {
        return new Microtime((long)JsonRead.LargeInteger(ref reader, long.MinValue, long.MaxValue));
    }

    /// <inheritdoc/>
    public static void WriteKey(JsonWriter writer, Microtime value)
    {
        writer.NameNumber(value.Microseconds);
    }

    /// <inheritdoc/>
    public static Microtime ReadKey(ReadOnlySpan<byte> key)
    {
        return new Microtime((long)JsonRead.IntegerKey(key, long.MinValue, long.MaxValue));
    }
}
