using System;
using System.Buffers.Binary;
using System.Text.Json;

namespace ProtoPacket.Codecs;

/// <summary>
/// The codec of an <c>f128</c>, which is its little-endian IEEE 754 bits.
/// </summary>
/// <remarks>
/// <list type="bullet">
/// <item>A reader takes no NaN but the one NaN, and no <c>-0.0</c>.</item>
/// <item>The values are ordered by number, with NaN last.</item>
/// <item>In JSON, a value is the text of its shortest decimal, or of its name. (ex: <c>"0.1"</c>)</item>
/// <item>A JSON number isn't read, since it would lose precision as an <c>f64</c>.</item>
/// </list>
/// </remarks>
public readonly struct F128Codec : ICodec<Float128>
{
    /// <inheritdoc/>
    public static int Size => 16;

    /// <inheritdoc/>
    public static void Write(ref PacketWriter writer, Float128 value, int levels)
    {
        writer.WriteU128(value.Bits);
    }

    /// <inheritdoc/>
    public static Float128 Read(ReadOnlySpan<byte> source, int levels)
    {
        Check.Exact(source, 16);
        UInt128 bits = BinaryPrimitives.ReadUInt128LittleEndian(source);
        if (!Float128.IsValidBits(bits))
        {
            throw new PacketException(PacketError.InvalidFloat);
        }
        return Float128.FromBits(bits);
    }

    /// <inheritdoc/>
    public static int Compare(Float128 x, Float128 y)
    {
        return x.CompareTo(y);
    }

    /// <inheritdoc/>
    public static bool AreEqual(Float128 x, Float128 y)
    {
        return x == y;
    }

    /// <inheritdoc/>
    public static int Hash(Float128 value)
    {
        return value.GetHashCode();
    }

    /// <inheritdoc/>
    public static void WriteJson(JsonWriter writer, Float128 value, int levels)
    {
        writer.Text(value.ToString());
    }

    /// <inheritdoc/>
    public static Float128 ReadJson(ref Utf8JsonReader reader, int levels)
    {
        if (reader.TokenType != JsonTokenType.String)
        {
            throw JsonRead.Unexpected(ref reader, "the text of an f128");
        }
        return Float128Text.Parse(JsonRead.Text(ref reader))
            ?? throw PacketException.Json("expected the text of an f128");
    }
}
