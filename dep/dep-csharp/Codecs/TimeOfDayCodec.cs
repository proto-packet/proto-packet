using System;
using System.Buffers.Binary;
using System.Text.Json;

namespace ProtoPacket.Codecs;

/// <summary>
/// The codec of a <c>timeofday</c>: the little-endian <c>u64</c> of its nanoseconds since midnight.
/// </summary>
/// <remarks>
/// In JSON, a value is its ISO 8601 time. (ex: <c>09:30:00.25</c>)
/// </remarks>
public readonly struct TimeOfDayCodec : ICodec<TimeOfDay>
{
    /// <inheritdoc/>
    public static int Size => 8;

    /// <inheritdoc/>
    public static bool IsTextKey => true;

    /// <inheritdoc/>
    public static void Write(ref PacketWriter writer, TimeOfDay value, int levels)
    {
        writer.WriteU64(value.Nanoseconds);
    }

    /// <inheritdoc/>
    public static TimeOfDay Read(ReadOnlySpan<byte> source, int levels)
    {
        Check.Exact(source, 8);
        ulong nanoseconds = BinaryPrimitives.ReadUInt64LittleEndian(source);
        if (nanoseconds >= TimeOfDay.Day)
        {
            throw new PacketException(PacketError.InvalidTimeOfDay);
        }
        return new TimeOfDay(nanoseconds);
    }

    /// <inheritdoc/>
    public static int Compare(TimeOfDay x, TimeOfDay y)
    {
        return x.CompareTo(y);
    }

    /// <inheritdoc/>
    public static bool AreEqual(TimeOfDay x, TimeOfDay y)
    {
        return x == y;
    }

    /// <inheritdoc/>
    public static int Hash(TimeOfDay value)
    {
        return value.GetHashCode();
    }

    /// <inheritdoc/>
    public static void WriteJson(JsonWriter writer, TimeOfDay value, int levels)
    {
        writer.Text(TimeOfDayText.Format(value.Nanoseconds));
    }

    /// <inheritdoc/>
    public static TimeOfDay ReadJson(ref Utf8JsonReader reader, int levels)
    {
        if (reader.TokenType != JsonTokenType.String)
        {
            throw JsonRead.Unexpected(ref reader, "a time of day");
        }
        return ReadKey(JsonRead.Utf8(ref reader));
    }

    /// <inheritdoc/>
    public static void WriteKey(JsonWriter writer, TimeOfDay value)
    {
        writer.NameText(TimeOfDayText.Format(value.Nanoseconds));
    }

    /// <inheritdoc/>
    public static TimeOfDay ReadKey(ReadOnlySpan<byte> key)
    {
        return TimeOfDayText.Parse(key) is ulong nanoseconds
            ? new TimeOfDay(nanoseconds)
            : throw PacketException.Json("expected a time of day");
    }
}
