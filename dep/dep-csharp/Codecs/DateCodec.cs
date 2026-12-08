using System;
using System.Buffers.Binary;
using System.Text.Json;

namespace ProtoPacket.Codecs;

/// <summary>
/// The codec of a <c>date</c>, which is the little-endian <c>i32</c> of its days since 1970-01-01.
/// </summary>
/// <remarks>
/// In JSON, a value is its ISO 8601 calendar date. (ex: <c>2026-11-22</c>)
/// </remarks>
public readonly struct DateCodec : ICodec<Date>
{
    /// <inheritdoc/>
    public static int Size => 4;

    /// <inheritdoc/>
    public static bool IsPlain => BitConverter.IsLittleEndian;

    /// <inheritdoc/>
    public static bool IsTextKey => true;

    /// <inheritdoc/>
    public static void Write(ref PacketWriter writer, Date value, int levels)
    {
        writer.WriteU32((uint)value.Days);
    }

    /// <inheritdoc/>
    public static Date Read(ReadOnlySpan<byte> source, int levels)
    {
        Check.Exact(source, 4);
        return new Date(BinaryPrimitives.ReadInt32LittleEndian(source));
    }

    /// <inheritdoc/>
    public static int Compare(Date x, Date y)
    {
        return x.CompareTo(y);
    }

    /// <inheritdoc/>
    public static bool AreEqual(Date x, Date y)
    {
        return x == y;
    }

    /// <inheritdoc/>
    public static int Hash(Date value)
    {
        return value.GetHashCode();
    }

    /// <inheritdoc/>
    public static void WriteJson(JsonWriter writer, Date value, int levels)
    {
        writer.Text(DateText.Format(value.Days));
    }

    /// <inheritdoc/>
    public static Date ReadJson(ref Utf8JsonReader reader, int levels)
    {
        if (reader.TokenType != JsonTokenType.String)
        {
            throw JsonRead.Unexpected(ref reader, "a date");
        }
        return ReadKey(JsonRead.Utf8(ref reader));
    }

    /// <inheritdoc/>
    public static void WriteKey(JsonWriter writer, Date value)
    {
        writer.NameText(DateText.Format(value.Days));
    }

    /// <inheritdoc/>
    public static Date ReadKey(ReadOnlySpan<byte> key)
    {
        return DateText.Parse(key) is int days
            ? new Date(days)
            : throw PacketException.Json("expected a date");
    }
}
