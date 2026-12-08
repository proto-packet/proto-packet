using System;
using System.Buffers.Binary;
using System.Text.Json;

namespace ProtoPacket.Codecs;

/// <summary>
/// The codec of a <c>nanotime</c>: the little-endian <c>i64</c> of its nanoseconds since 1970.
/// </summary>
/// <remarks>
/// In JSON, a value is the text of its number, like an <c>i64</c>.
/// </remarks>
public readonly struct NanotimeCodec : ICodec<Nanotime>
{
    /// <inheritdoc/>
    public static int Size => 8;

    /// <inheritdoc/>
    public static bool IsPlain => BitConverter.IsLittleEndian;

    /// <inheritdoc/>
    public static bool IsTextKey => true;

    /// <inheritdoc/>
    public static void Write(ref PacketWriter writer, Nanotime value, int levels)
    {
        writer.WriteU64((ulong)value.Nanoseconds);
    }

    /// <inheritdoc/>
    public static Nanotime Read(ReadOnlySpan<byte> source, int levels)
    {
        Check.Exact(source, 8);
        return new Nanotime(BinaryPrimitives.ReadInt64LittleEndian(source));
    }

    /// <inheritdoc/>
    public static int Compare(Nanotime x, Nanotime y)
    {
        return x.CompareTo(y);
    }

    /// <inheritdoc/>
    public static bool AreEqual(Nanotime x, Nanotime y)
    {
        return x == y;
    }

    /// <inheritdoc/>
    public static int Hash(Nanotime value)
    {
        return value.GetHashCode();
    }

    /// <inheritdoc/>
    public static void WriteJson(JsonWriter writer, Nanotime value, int levels)
    {
        writer.Quoted(value.Nanoseconds);
    }

    /// <inheritdoc/>
    public static Nanotime ReadJson(ref Utf8JsonReader reader, int levels)
    {
        return new Nanotime((long)JsonRead.LargeInteger(ref reader, long.MinValue, long.MaxValue));
    }

    /// <inheritdoc/>
    public static void WriteKey(JsonWriter writer, Nanotime value)
    {
        writer.NameNumber(value.Nanoseconds);
    }

    /// <inheritdoc/>
    public static Nanotime ReadKey(ReadOnlySpan<byte> key)
    {
        return new Nanotime((long)JsonRead.IntegerKey(key, long.MinValue, long.MaxValue));
    }
}
