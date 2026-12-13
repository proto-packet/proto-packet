using System;
using System.Numerics;
using ProtoPacket.Codecs;

namespace ProtoPacket;

/// <summary>
/// A 128-bit floating point number, kept as its IEEE 754 bits.
/// </summary>
/// <remarks>
/// <list type="bullet">
/// <item><c>-0.0</c> is <c>0.0</c>, and every NaN is the one NaN.</item>
/// <item>It is equal by its bits, and ordered by number with the NaN last.</item>
/// <item>.NET has no <c>f128</c>, so it converts to and from a <c>double</c> and its exact text.</item>
/// </list>
/// </remarks>
public readonly struct Float128 : IEquatable<Float128>, IComparable<Float128>
{
    /// <summary>
    /// The number of fraction bits.
    /// </summary>
    internal const int FractionBits = 112;

    /// <summary>
    /// The exponent bias.
    /// </summary>
    internal const int Bias = 16383;

    /// <summary>
    /// The exponent of the lowest bit of a subnormal float. (<c>2^-16494</c>)
    /// </summary>
    internal const int MinBitExponent = 1 - Bias - FractionBits;

    private readonly UInt128 _bits;

    private Float128(UInt128 bits)
    {
        _bits = bits;
    }

    /// <summary>
    /// Gets the bits of the one NaN.
    /// </summary>
    public static UInt128 NaNBits => new UInt128(0x7FFF_8000_0000_0000, 0);

    /// <summary>
    /// Gets the one NaN.
    /// </summary>
    public static Float128 NaN => new Float128(NaNBits);

    /// <summary>
    /// Gets positive infinity.
    /// </summary>
    public static Float128 PositiveInfinity => new Float128(ExponentMask);

    /// <summary>
    /// Gets negative infinity.
    /// </summary>
    public static Float128 NegativeInfinity => new Float128(ExponentMask | SignBit);

    /// <summary>
    /// Gets the bits of the exponent.
    /// </summary>
    internal static UInt128 ExponentMask => new UInt128(0x7FFF_0000_0000_0000, 0);

    /// <summary>
    /// Gets the bits of the fraction, below the exponent.
    /// </summary>
    internal static UInt128 FractionMask => (UInt128.One << FractionBits) - 1;

    /// <summary>
    /// Gets the sign bit.
    /// </summary>
    private static UInt128 SignBit => UInt128.One << 127;

    /// <summary>
    /// Gets the bits.
    /// </summary>
    public UInt128 Bits => _bits;

    /// <summary>
    /// Checks if the float is the NaN.
    /// </summary>
    public bool IsNaN => _bits == NaNBits;

    /// <summary>
    /// Checks if the float is neither infinite nor the NaN.
    /// </summary>
    public bool IsFinite => (_bits & ExponentMask) != ExponentMask;

    /// <summary>
    /// Checks if the float is less than 0, or is negative infinity.
    /// </summary>
    public bool IsNegative => (_bits & SignBit) != 0;

    /// <summary>
    /// Converts the <paramref name="value"/> to a float, which is exact.
    /// </summary>
    public static implicit operator Float128(double value)
    {
        return FromDouble(value);
    }

    /// <summary>
    /// Converts the <paramref name="value"/> to the nearest <c>double</c>.
    /// </summary>
    public static explicit operator double(Float128 value)
    {
        return value.ToDouble();
    }

    /// <summary>
    /// Checks if two floats have the same bits.
    /// </summary>
    public static bool operator ==(Float128 left, Float128 right)
    {
        return left._bits == right._bits;
    }

    /// <summary>
    /// Checks if two floats don't have the same bits.
    /// </summary>
    public static bool operator !=(Float128 left, Float128 right)
    {
        return left._bits != right._bits;
    }

    /// <summary>
    /// Checks if the <paramref name="left"/> float is before the <paramref name="right"/> one.
    /// </summary>
    public static bool operator <(Float128 left, Float128 right)
    {
        return left.CompareTo(right) < 0;
    }

    /// <summary>
    /// Checks if the <paramref name="left"/> float is at or before the <paramref name="right"/> one.
    /// </summary>
    public static bool operator <=(Float128 left, Float128 right)
    {
        return left.CompareTo(right) <= 0;
    }

    /// <summary>
    /// Checks if the <paramref name="left"/> float is after the <paramref name="right"/> one.
    /// </summary>
    public static bool operator >(Float128 left, Float128 right)
    {
        return left.CompareTo(right) > 0;
    }

    /// <summary>
    /// Checks if the <paramref name="left"/> float is at or after the <paramref name="right"/> one.
    /// </summary>
    public static bool operator >=(Float128 left, Float128 right)
    {
        return left.CompareTo(right) >= 0;
    }

    /// <summary>
    /// Checks if the <paramref name="bits"/> are a float. <c>-0.0</c> and any NaN but the one NaN aren't.
    /// </summary>
    public static bool IsValidBits(UInt128 bits)
    {
        return IsNaNBits(bits) ? bits == NaNBits : bits != SignBit;
    }

    /// <summary>
    /// Creates the float of the <paramref name="bits"/>.
    /// </summary>
    /// <exception cref="ArgumentException">The bits are <c>-0.0</c> or another NaN.</exception>
    public static Float128 FromBits(UInt128 bits)
    {
        if (!IsValidBits(bits))
        {
            throw new ArgumentException("the bits are -0.0 or a NaN that isn't the one NaN", nameof(bits));
        }
        return new Float128(bits);
    }

    /// <summary>
    /// Creates the float of the <paramref name="bits"/>, as <c>0.0</c> or the one NaN when they aren't a float.
    /// </summary>
    public static Float128 FromBitsNormalized(UInt128 bits)
    {
        if (IsNaNBits(bits))
        {
            return NaN;
        }
        return new Float128(bits == SignBit ? UInt128.Zero : bits);
    }

    /// <summary>
    /// Creates the float of the <paramref name="value"/>, which is exact.
    /// </summary>
    /// <remarks>
    /// Any NaN is the NaN, and <c>-0.0</c> is <c>0.0</c>.
    /// </remarks>
    public static Float128 FromDouble(double value)
    {
        ulong bits = BitConverter.DoubleToUInt64Bits(value);
        UInt128 sign = (UInt128)(bits >> 63) << 127;
        int exponent = (int)((bits >> 52) & 0x7FF);
        ulong fraction = bits & ((1UL << 52) - 1);
        UInt128 magnitude;
        if (exponent == 0x7FF)
        {
            magnitude = ExponentMask | fraction;
        }
        else if (exponent == 0 && fraction == 0)
        {
            magnitude = UInt128.Zero;
        }
        else if (exponent == 0)
        {
            int top = 63 - BitOperations.LeadingZeroCount(fraction);
            UInt128 biased = (UInt128)(top - 1074 + Bias);
            UInt128 shifted = ((UInt128)fraction << (FractionBits - top)) & FractionMask;
            magnitude = (biased << FractionBits) | shifted;
        }
        else
        {
            UInt128 biased = (UInt128)(exponent - 1023 + Bias);
            magnitude = (biased << FractionBits) | ((UInt128)fraction << 60);
        }
        return FromBitsNormalized(sign | magnitude);
    }

    /// <summary>
    /// Gets the <c>double</c> nearest to the float, with ties to even.
    /// </summary>
    /// <remarks>
    /// A float past the largest <c>double</c> is infinite.
    /// </remarks>
    public double ToDouble()
    {
        ulong sign = IsNegative ? 1UL << 63 : 0;
        ulong magnitude;
        if (TryGetParts(out UInt128 significand, out int bitExponent))
        {
            magnitude = RoundToDouble(significand, bitExponent);
        }
        else if (IsNaN)
        {
            return double.NaN;
        }
        else
        {
            magnitude = 0x7FF0_0000_0000_0000;
        }
        return BitConverter.UInt64BitsToDouble(sign | magnitude);
    }

    /// <summary>
    /// Parses the <paramref name="text"/> of a float. (ex: <c>-1.25e-3</c>)
    /// </summary>
    /// <remarks>
    /// <list type="bullet">
    /// <item>The text is a decimal number, <c>NaN</c>, <c>Infinity</c> or <c>-Infinity</c>.</item>
    /// <item>The float is the nearest to the number, with ties to even.</item>
    /// <item>A number past the largest float is infinite.</item>
    /// <item>Trailing digits past full precision fold into a sticky digit.</item>
    /// </list>
    /// </remarks>
    /// <exception cref="FormatException">The text isn't a float.</exception>
    public static Float128 Parse(string text)
    {
        return TryParse(text, out Float128 value)
            ? value
            : throw new FormatException("the text isn't an f128");
    }

    /// <summary>
    /// Parses the <paramref name="text"/> of a float, like <see cref="Parse"/>.
    /// </summary>
    /// <returns><c>false</c> if the text isn't a float.</returns>
    public static bool TryParse(string text, out Float128 value)
    {
        ArgumentNullException.ThrowIfNull(text);
        Float128? parsed = Float128Text.Parse(text);
        value = parsed.GetValueOrDefault();
        return parsed.HasValue;
    }

    /// <inheritdoc/>
    public bool Equals(Float128 other)
    {
        return _bits == other._bits;
    }

    /// <inheritdoc/>
    public override bool Equals(object? obj)
    {
        return obj is Float128 other && Equals(other);
    }

    /// <inheritdoc/>
    public override int GetHashCode()
    {
        return _bits.GetHashCode();
    }

    /// <inheritdoc/>
    public int CompareTo(Float128 other)
    {
        return OrderKey().CompareTo(other.OrderKey());
    }

    /// <summary>
    /// Gets the shortest decimal that is read back as the float, laid out like an <c>f64</c> in JSON.
    /// </summary>
    /// <remarks>
    /// The NaN is <c>NaN</c>, and the infinities are <c>Infinity</c> and <c>-Infinity</c>.
    /// </remarks>
    public override string ToString()
    {
        return Float128Text.Format(this);
    }

    /// <summary>
    /// Gets the integer significand and the exponent of its lowest bit, if the float is finite.
    /// </summary>
    /// <remarks>
    /// The float is the significand times 2 to the exponent, without its sign.
    /// </remarks>
    internal bool TryGetParts(out UInt128 significand, out int bitExponent)
    {
        significand = UInt128.Zero;
        bitExponent = 0;
        if (!IsFinite)
        {
            return false;
        }
        int exponent = (int)((_bits & ExponentMask) >> FractionBits);
        UInt128 fraction = _bits & FractionMask;
        significand = exponent == 0 ? fraction : fraction | (UInt128.One << FractionBits);
        bitExponent = exponent == 0 ? MinBitExponent : exponent - 1 + MinBitExponent;
        return true;
    }

    /// <summary>
    /// Checks if the <paramref name="bits"/> are any NaN.
    /// </summary>
    private static bool IsNaNBits(UInt128 bits)
    {
        return (bits & ~SignBit) > ExponentMask;
    }

    /// <summary>
    /// Gets the bits of the <c>double</c> magnitude nearest to the significand times 2 to the exponent.
    /// </summary>
    private static ulong RoundToDouble(UInt128 significand, int bitExponent)
    {
        if (significand == UInt128.Zero)
        {
            return 0;
        }
        int top = 127 - (int)UInt128.LeadingZeroCount(significand);
        int exponent = top + bitExponent;
        if (exponent > 1023)
        {
            return 0x7FF0_0000_0000_0000;
        }
        int lowExponent = Math.Max(exponent - 52, -1074);
        int shift = lowExponent - bitExponent;
        if (shift <= 0)
        {
            return DoubleBits(lowExponent, (ulong)(significand << -shift));
        }
        if (shift > 128)
        {
            return 0;
        }
        UInt128 quotient = shift == 128 ? UInt128.Zero : significand >> shift;
        UInt128 rest = significand & (UInt128.MaxValue >> (128 - shift));
        UInt128 half = UInt128.One << (shift - 1);
        bool isUp = rest > half || (rest == half && (quotient & 1) == 1);
        return DoubleBits(lowExponent, (ulong)quotient + (isUp ? 1UL : 0UL));
    }

    /// <summary>
    /// Gets the bits of the <c>double</c> of the significand times 2 to the low exponent.
    /// </summary>
    /// <remarks>
    /// <list type="bullet">
    /// <item>The significand is less than <c>2^53</c>, or is <c>2^53</c> from rounding up.</item>
    /// <item>A normal significand has its 53rd bit, which adds 1 to the exponent bits.</item>
    /// </list>
    /// </remarks>
    private static ulong DoubleBits(int lowExponent, ulong significand)
    {
        ulong exponentBits = significand >> 52 != 0 ? (ulong)(lowExponent + 1074) << 52 : 0;
        return exponentBits + significand;
    }

    /// <summary>
    /// Gets the key whose order is the order of the float.
    /// </summary>
    /// <remarks>
    /// The bits of a negative float are flipped, and a positive float gets its sign bit.
    /// </remarks>
    private UInt128 OrderKey()
    {
        return IsNegative ? ~_bits : _bits | SignBit;
    }
}
