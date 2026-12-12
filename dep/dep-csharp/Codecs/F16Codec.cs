using System;
using System.Buffers.Binary;
using System.Globalization;
using System.Numerics;
using System.Text.Json;

namespace ProtoPacket.Codecs;

/// <summary>
/// The codec of an <c>f16</c>, which is its little-endian IEEE 754 bits.
/// </summary>
/// <remarks>
/// <list type="bullet">
/// <item>Every NaN is written as the one NaN, and <c>-0.0</c> is written as <c>0.0</c>.</item>
/// <item>A reader takes no other NaN, and no <c>-0.0</c>.</item>
/// <item>The values are ordered by number, with NaN last.</item>
/// <item>In JSON, a value is its shortest number, or the text of its name. (ex: <c>NaN</c>)</item>
/// <item>A JSON number is read as the nearest value, and one past the largest is rejected.</item>
/// </list>
/// </remarks>
public readonly struct F16Codec : ICodec<Half>
{
    /// <summary>
    /// The bits of the one NaN.
    /// </summary>
    public const ushort NaNBits = 0x7E00;

    /// <inheritdoc/>
    public static int Size => 2;

    /// <inheritdoc/>
    public static void Write(ref PacketWriter writer, Half value, int levels)
    {
        writer.WriteU16(Bits(value));
    }

    /// <inheritdoc/>
    public static Half Read(ReadOnlySpan<byte> source, int levels)
    {
        Check.Exact(source, 2);
        ushort bits = BinaryPrimitives.ReadUInt16LittleEndian(source);
        Half value = BitConverter.UInt16BitsToHalf(bits);
        if (Half.IsNaN(value) ? bits != NaNBits : bits == 0x8000)
        {
            throw new PacketException(PacketError.InvalidFloat);
        }
        return value;
    }

    /// <inheritdoc/>
    public static int Compare(Half x, Half y)
    {
        if (Half.IsNaN(x) || Half.IsNaN(y))
        {
            return Half.IsNaN(x).CompareTo(Half.IsNaN(y));
        }
        return x < y ? -1 : x > y ? 1 : 0;
    }

    /// <inheritdoc/>
    public static bool AreEqual(Half x, Half y)
    {
        return Bits(x) == Bits(y);
    }

    /// <inheritdoc/>
    public static int Hash(Half value)
    {
        return Bits(value).GetHashCode();
    }

    /// <inheritdoc/>
    public static void WriteJson(JsonWriter writer, Half value, int levels)
    {
        writer.F64(ToShortestDouble(value));
    }

    /// <inheritdoc/>
    public static Half ReadJson(ref Utf8JsonReader reader, int levels)
    {
        double number = JsonRead.F64(ref reader);
        Half value = (Half)number;
        if (double.IsFinite(number) && !Half.IsFinite(value))
        {
            throw PacketException.Json("a number is too large for an f16");
        }
        return value;
    }

    /// <summary>
    /// Gets the shortest <c>f64</c> that is read back as the <paramref name="value"/>. (ex: <c>0.1</c>)
    /// </summary>
    /// <remarks>
    /// <list type="bullet">
    /// <item>It is the value of the shortest decimal of the value, as Rust finds it.</item>
    /// <item>The decimal of each count of digits is rounded with ties to even.</item>
    /// </list>
    /// </remarks>
    public static double ToShortestDouble(Half value)
    {
        double exact = (double)value;
        if (!double.IsFinite(exact) || exact == 0)
        {
            return exact;
        }
        ushort bits = Bits(value);
        for (int digits = 1; digits <= 5; digits++)
        {
            double shortest = Round(exact, digits);
            if (Bits((Half)shortest) == bits)
            {
                return shortest;
            }
        }
        return exact;
    }

    /// <summary>
    /// Gets the bits the <paramref name="value"/> is stored as.
    /// </summary>
    private static ushort Bits(Half value)
    {
        if (Half.IsNaN(value))
        {
            return NaNBits;
        }
        return value == Half.Zero ? (ushort)0 : BitConverter.HalfToUInt16Bits(value);
    }

    /// <summary>
    /// Rounds the finite <paramref name="value"/> to the <paramref name="digits"/>, with ties to even.
    /// </summary>
    /// <remarks>
    /// The value of an <c>f16</c> is a normal <c>f64</c>, so its decimal is exact.
    /// </remarks>
    private static double Round(double value, int digits)
    {
        ulong bits = BitConverter.DoubleToUInt64Bits(Math.Abs(value));
        ulong mantissa = (bits & ((1UL << 52) - 1)) | (1UL << 52);
        int exponent = (int)(bits >> 52) - 1075;
        BigInteger number = exponent >= 0
            ? new BigInteger(mantissa) << exponent
            : new BigInteger(mantissa) * BigInteger.Pow(5, -exponent);
        int power = Math.Min(exponent, 0);
        int drop = number.ToString(CultureInfo.InvariantCulture).Length - digits;
        if (drop > 0)
        {
            BigInteger divisor = BigInteger.Pow(10, drop);
            BigInteger quotient = BigInteger.DivRem(number, divisor, out BigInteger rest);
            int half = BigInteger.Compare(rest * 2, divisor);
            number = half > 0 || (half == 0 && !quotient.IsEven) ? quotient + 1 : quotient;
            power += drop;
        }
        string sign = value < 0 ? "-" : "";
        string text = string.Create(CultureInfo.InvariantCulture, $"{sign}{number}E{power}");
        return double.Parse(text, NumberStyles.Float, CultureInfo.InvariantCulture);
    }
}
