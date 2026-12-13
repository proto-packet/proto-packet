using System;
using System.Buffers.Binary;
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
    /// It uses the exact IEEE 754 rounding interval so asymmetric powers of 2 stay minimal.
    /// </remarks>
    public static double ToShortestDouble(Half value)
    {
        double exact = (double)value;
        if (!double.IsFinite(exact) || exact == 0)
        {
            return exact;
        }
        ushort bits = Bits(value);
        ushort magBits = (ushort)(bits & 0x7FFF);
        bool isEven = (magBits & 1) == 0;
        int expField = magBits >> 10;
        ulong frac = (ulong)(magBits & 0x03FF);
        (ulong sig, int bitExp) = expField == 0
            ? (frac, 1 - 15 - 10)
            : (frac | (1UL << 10), expField - 15 - 10);
        bool asymmetric = expField > 1 && frac == 0;
        (UInt128 rVal, UInt128 dLo, UInt128 dHi, int commonExp) = asymmetric
            ? ((UInt128)sig << 2, UInt128.One, (UInt128)2, bitExp - 2)
            : ((UInt128)sig << 1, UInt128.One, UInt128.One, bitExp - 1);

        UInt128 s = UInt128.One;
        if (commonExp >= 0)
        {
            rVal <<= commonExp;
            dLo <<= commonExp;
            dHi <<= commonExp;
        }
        else
        {
            s <<= -commonExp;
        }

        int k = 0;
        UInt128 hi = rVal + dHi;
        while (hi > 10 * s || (isEven && hi == 10 * s))
        {
            s *= 10;
            k++;
        }
        while (hi < s || (!isEven && hi == s))
        {
            rVal *= 10;
            dLo *= 10;
            dHi *= 10;
            hi = rVal + dHi;
            k--;
        }

        ulong digits = 0;
        while (true)
        {
            ulong digit = (ulong)(rVal / s);
            rVal %= s;
            bool lowOk = isEven ? rVal <= dLo : rVal < dLo;
            bool highOk = isEven ? rVal + dHi >= s : rVal + dHi > s;
            if (!lowOk && !highOk)
            {
                digits = digits * 10 + digit;
                rVal *= 10;
                dLo *= 10;
                dHi *= 10;
                k--;
            }
            else if (lowOk && !highOk)
            {
                digits = digits * 10 + digit;
                break;
            }
            else if (!lowOk && highOk)
            {
                digits = digits * 10 + digit + 1;
                break;
            }
            else
            {
                int cmp = (rVal * 2).CompareTo(s);
                ulong chosen = cmp < 0 ? digit : cmp > 0 ? digit + 1 : digit + (digit & 1);
                digits = digits * 10 + chosen;
                break;
            }
        }

        double mag = k >= 0 ? digits * Pow10(k) : digits / Pow10(-k);
        return (bits & 0x8000) != 0 ? -mag : mag;
    }

    /// <summary>
    /// Computes <c>10^exp</c> as a <c>double</c>.
    /// </summary>
    private static double Pow10(int exp)
    {
        double result = 1.0;
        double factor = 10.0;
        while (exp > 0)
        {
            if ((exp & 1) != 0)
            {
                result *= factor;
            }
            exp >>= 1;
            if (exp > 0)
            {
                factor *= factor;
            }
        }
        return result;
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
}
