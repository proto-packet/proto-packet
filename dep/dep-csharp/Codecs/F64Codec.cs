using System;
using System.Buffers.Binary;
using System.Text.Json;

namespace ProtoPacket.Codecs;

/// <summary>
/// The codec of an <c>f64</c>, which is its little-endian IEEE 754 bits.
/// </summary>
/// <remarks>
/// <list type="bullet">
/// <item>Every NaN is written as the one NaN, and <c>-0.0</c> is written as <c>0.0</c>.</item>
/// <item>A reader takes no other NaN, and no <c>-0.0</c>.</item>
/// <item>The values are ordered by number, with NaN last.</item>
/// <item>In JSON, a value is its shortest number, or the text of its name. (ex: <c>NaN</c>)</item>
/// </list>
/// </remarks>
public readonly struct F64Codec : ICodec<double>
{
    /// <summary>
    /// The bits of the one NaN.
    /// </summary>
    public const ulong NaNBits = 0x7FF8000000000000UL;

    /// <inheritdoc/>
    public static int Size => 8;

    /// <inheritdoc/>
    public static void Write(ref PacketWriter writer, double value, int levels)
    {
        writer.WriteU64(Bits(value));
    }

    /// <inheritdoc/>
    public static double Read(ReadOnlySpan<byte> source, int levels)
    {
        Check.Exact(source, 8);
        ulong bits = BinaryPrimitives.ReadUInt64LittleEndian(source);
        double value = BitConverter.UInt64BitsToDouble(bits);
        if (double.IsNaN(value) ? bits != NaNBits : bits == 0x8000000000000000UL)
        {
            throw new PacketException(PacketError.InvalidFloat);
        }
        return value;
    }

    /// <inheritdoc/>
    public static int Compare(double x, double y)
    {
        if (double.IsNaN(x) || double.IsNaN(y))
        {
            return double.IsNaN(x).CompareTo(double.IsNaN(y));
        }
        return x < y ? -1 : x > y ? 1 : 0;
    }

    /// <inheritdoc/>
    public static bool AreEqual(double x, double y)
    {
        return Bits(x) == Bits(y);
    }

    /// <inheritdoc/>
    public static int Hash(double value)
    {
        return Bits(value).GetHashCode();
    }

    /// <inheritdoc/>
    public static void WriteJson(JsonWriter writer, double value, int levels)
    {
        writer.F64(value);
    }

    /// <inheritdoc/>
    public static double ReadJson(ref Utf8JsonReader reader, int levels)
    {
        return JsonRead.F64(ref reader);
    }

    /// <summary>
    /// Gets the bits the <paramref name="value"/> is stored as.
    /// </summary>
    private static ulong Bits(double value)
    {
        if (double.IsNaN(value))
        {
            return NaNBits;
        }
        return value == 0 ? 0 : BitConverter.DoubleToUInt64Bits(value);
    }
}
