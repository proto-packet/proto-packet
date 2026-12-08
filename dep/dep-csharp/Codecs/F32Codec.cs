using System;
using System.Buffers.Binary;
using System.Text.Json;

namespace ProtoPacket.Codecs;

/// <summary>
/// The codec of an <c>f32</c>, which is its little-endian IEEE 754 bits.
/// </summary>
/// <remarks>
/// <list type="bullet">
/// <item>Every NaN is written as the one NaN, and <c>-0.0</c> is written as <c>0.0</c>.</item>
/// <item>A reader takes no other NaN, and no <c>-0.0</c>.</item>
/// <item>The values are ordered by number, with NaN last.</item>
/// <item>In JSON, a value is its shortest number, or the text of its name. (ex: <c>NaN</c>)</item>
/// </list>
/// </remarks>
public readonly struct F32Codec : ICodec<float>
{
    /// <summary>
    /// The bits of the one NaN.
    /// </summary>
    public const uint NaNBits = 0x7FC00000U;

    /// <inheritdoc/>
    public static int Size => 4;

    /// <inheritdoc/>
    public static void Write(ref PacketWriter writer, float value, int levels)
    {
        writer.WriteU32(Bits(value));
    }

    /// <inheritdoc/>
    public static float Read(ReadOnlySpan<byte> source, int levels)
    {
        Check.Exact(source, 4);
        uint bits = BinaryPrimitives.ReadUInt32LittleEndian(source);
        float value = BitConverter.UInt32BitsToSingle(bits);
        if (float.IsNaN(value) ? bits != NaNBits : bits == 0x80000000U)
        {
            throw new PacketException(PacketError.InvalidFloat);
        }
        return value;
    }

    /// <inheritdoc/>
    public static int Compare(float x, float y)
    {
        if (float.IsNaN(x) || float.IsNaN(y))
        {
            return float.IsNaN(x).CompareTo(float.IsNaN(y));
        }
        return x < y ? -1 : x > y ? 1 : 0;
    }

    /// <inheritdoc/>
    public static bool AreEqual(float x, float y)
    {
        return Bits(x) == Bits(y);
    }

    /// <inheritdoc/>
    public static int Hash(float value)
    {
        return Bits(value).GetHashCode();
    }

    /// <inheritdoc/>
    public static void WriteJson(JsonWriter writer, float value, int levels)
    {
        writer.F32(value);
    }

    /// <inheritdoc/>
    public static float ReadJson(ref Utf8JsonReader reader, int levels)
    {
        return JsonRead.F32(ref reader);
    }

    /// <summary>
    /// Gets the bits the <paramref name="value"/> is stored as.
    /// </summary>
    private static uint Bits(float value)
    {
        if (float.IsNaN(value))
        {
            return NaNBits;
        }
        return value == 0 ? 0 : BitConverter.SingleToUInt32Bits(value);
    }
}
