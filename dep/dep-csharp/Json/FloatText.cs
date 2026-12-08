using System;
using System.Globalization;
using System.Numerics;

namespace ProtoPacket.Codecs;

/// <summary>
/// The shortest text of a finite float that reads back as it, like Rust's <c>serde_json</c>.
/// </summary>
/// <remarks>
/// <list type="bullet">
/// <item>The digits are the fewest that read back as the float, and the closest of those.</item>
/// <item>A float halfway between the two closest is written with the even digits.</item>
/// <item>A float has a point in a range of exponents, and an exponent outside it.</item>
/// <item>.NET finds the digits of most floats, and the others are found exactly.</item>
/// </list>
/// </remarks>
public static class FloatText
{
    /// <summary>
    /// The most bytes of the text of a float.
    /// </summary>
    public const int MaxLength = 32;

    /// <summary>
    /// Writes the text of the finite <paramref name="value"/> to the <paramref name="target"/>.
    /// </summary>
    /// <remarks>
    /// <c>-0.0</c> is written as <c>0.0</c>, since it is stored as <c>0.0</c>.
    /// </remarks>
    /// <returns>The length of the text.</returns>
    public static int Format(double value, Span<byte> target)
    {
        ulong bits = BitConverter.DoubleToUInt64Bits(value);
        int exponentBits = (int)(bits >> 52) & 0x7FF;
        ulong fraction = bits & ((1UL << 52) - 1);
        ulong mantissa = exponentBits == 0 ? fraction : fraction | (1UL << 52);
        int exponent = (exponentBits == 0 ? 1 : exponentBits) - 1075;
        Digits digits;
        if (mantissa == 0)
        {
            return Zero(target);
        }
        else if (Math.Abs(value) < 9007199254740992.0 && value == Math.Floor(value))
        {
            digits = Digits.OfInteger((ulong)Math.Abs(value));
        }
        else if (fraction == 0 || MayTie(mantissa, exponent, 18) || !TryDotNet(value, out digits))
        {
            digits = Exact(mantissa, exponent, fraction == 0 && exponentBits > 1, 17);
        }
        return Write(digits, value < 0, -5, 15, target);
    }

    /// <summary>
    /// Writes the text of the finite <paramref name="value"/> to the <paramref name="target"/>.
    /// </summary>
    /// <remarks>
    /// <c>-0.0</c> is written as <c>0.0</c>, since it is stored as <c>0.0</c>.
    /// </remarks>
    /// <returns>The length of the text.</returns>
    public static int Format(float value, Span<byte> target)
    {
        uint bits = BitConverter.SingleToUInt32Bits(value);
        int exponentBits = (int)(bits >> 23) & 0xFF;
        uint fraction = bits & ((1U << 23) - 1);
        ulong mantissa = exponentBits == 0 ? fraction : fraction | (1U << 23);
        int exponent = (exponentBits == 0 ? 1 : exponentBits) - 150;
        Digits digits;
        if (mantissa == 0)
        {
            return Zero(target);
        }
        else if (Math.Abs(value) < 16777216.0f && value == MathF.Floor(value))
        {
            digits = Digits.OfInteger((ulong)Math.Abs(value));
        }
        else if (fraction == 0 || MayTie(mantissa, exponent, 10) || !TryDotNet(value, out digits))
        {
            digits = Exact(mantissa, exponent, fraction == 0 && exponentBits > 1, 9);
        }
        return Write(digits, value < 0, -6, 12, target);
    }

    /// <summary>
    /// Writes the text of zero.
    /// </summary>
    private static int Zero(Span<byte> target)
    {
        "0.0"u8.CopyTo(target);
        return 3;
    }

    /// <summary>
    /// Checks if the float may be halfway between two candidates of its shortest digits.
    /// </summary>
    /// <remarks>
    /// <list type="bullet">
    /// <item>A float halfway between candidates of n digits has n + 1 significant digits.</item>
    /// <item>A float of more digits than the <paramref name="most"/> can't tie.</item>
    /// <item>Such a float is found exactly, so its digits are rounded to even like Rust's.</item>
    /// </list>
    /// </remarks>
    private static bool MayTie(ulong mantissa, int exponent, int most)
    {
        int zeros = BitOperations.TrailingZeroCount(mantissa);
        mantissa >>= zeros;
        exponent += zeros;
        UInt128 limit = UInt128Pow10(most);
        if (exponent < 0)
        {
            if (-exponent > Log5(limit))
            {
                return false;
            }
            return (UInt128)mantissa * UInt128Pow5(-exponent) < limit;
        }
        int fives = 0;
        while (fives < exponent && mantissa % 5 == 0)
        {
            mantissa /= 5;
            fives++;
        }
        int shift = exponent - fives;
        if (shift >= 64)
        {
            return false;
        }
        return ((UInt128)mantissa << shift) < limit;
    }

    /// <summary>
    /// Gets the shortest digits of the <paramref name="value"/> from .NET, if they read back as it.
    /// </summary>
    private static bool TryDotNet<T>(T value, out Digits digits)
        where T : IBinaryFloatingPointIeee754<T>
    {
        Span<char> text = stackalloc char[MaxLength];
        digits = default;
        if (!value.TryFormat(text, out int length, "R", CultureInfo.InvariantCulture))
        {
            return false;
        }
        text = text[..length];
        if (T.Parse(text, NumberStyles.Float, CultureInfo.InvariantCulture) != value)
        {
            return false;
        }
        digits = Digits.Parse(text);
        return true;
    }

    /// <summary>
    /// Finds the shortest digits of the float exactly.
    /// </summary>
    /// <remarks>
    /// <list type="bullet">
    /// <item>The floats that read back as it are halfway to the floats beside it, or closer.</item>
    /// <item>The float below a power of 2 is half as far, unless at the least exponent.</item>
    /// <item>The halfway points read back as the float when its mantissa is even.</item>
    /// <item>The digits are the fewest of those, and the closest of the fewest.</item>
    /// <item>Of two digits as close, the even one is taken.</item>
    /// </list>
    /// </remarks>
    private static Digits Exact(ulong mantissa, int exponent, bool isLowerCloser, int most)
    {
        BigInteger value = new BigInteger(mantissa) * 4;
        BigInteger high = value + 2;
        BigInteger low = value - (isLowerCloser ? 1 : 2);
        bool isInclusive = mantissa % 2 == 0;
        int shift = exponent - 2;
        int first = FirstDigitExponent(value, shift);
        for (int count = 1; ; count++)
        {
            int last = first - count + 1;
            Scale scale = new Scale(last, shift);
            BigInteger scaledValue = scale.Of(value);
            BigInteger below = BigInteger.Divide(scaledValue, scale.Digits);
            BigInteger above = below + 1;
            BigInteger scaledLow = scale.Of(low);
            BigInteger scaledHigh = scale.Of(high);
            bool isBelowIn = scale.IsIn(below, scaledLow, scaledHigh, isInclusive);
            bool isAboveIn = scale.IsIn(above, scaledLow, scaledHigh, isInclusive);
            if (isBelowIn || isAboveIn || count >= most)
            {
                BigInteger fromBelow = scaledValue - below * scale.Digits;
                BigInteger toAbove = above * scale.Digits - scaledValue;
                bool isCloser = toAbove < fromBelow || (toAbove == fromBelow && !below.IsEven);
                bool isAbove = isAboveIn && (!isBelowIn || isCloser);
                return Digits.Of((ulong)(isAbove ? above : below), last);
            }
        }
    }

    /// <summary>
    /// Gets the decimal exponent of the first digit of the value times 2 to the shift.
    /// </summary>
    private static int FirstDigitExponent(BigInteger value, int shift)
    {
        double estimate = (BigInteger.Log10(value) + shift * Math.Log10(2.0));
        int exponent = (int)Math.Floor(estimate);
        while (new Scale(exponent, shift).Compare(1, value) > 0)
        {
            exponent--;
        }
        while (new Scale(exponent + 1, shift).Compare(1, value) <= 0)
        {
            exponent++;
        }
        return exponent;
    }

    /// <summary>
    /// Writes the <paramref name="digits"/>, with a point when the exponent is in a range.
    /// </summary>
    /// <remarks>
    /// The range is from the <paramref name="low"/> to the <paramref name="high"/> exponent.
    /// </remarks>
    /// <returns>The length of the text.</returns>
    private static int Write(Digits digits, bool isNegative, int low, int high, Span<byte> target)
    {
        Span<byte> text = stackalloc byte[20];
        int count = digits.Write(text);
        text = text[..count];
        int exponent = digits.Exponent + count - 1;
        int length = 0;
        if (isNegative)
        {
            target[length++] = (byte)'-';
        }
        if (exponent < low || exponent > high)
        {
            target[length++] = text[0];
            if (count > 1)
            {
                target[length++] = (byte)'.';
                text[1..].CopyTo(target[length..]);
                length += count - 1;
            }
            target[length++] = (byte)'e';
            target[length++] = exponent < 0 ? (byte)'-' : (byte)'+';
            Math.Abs(exponent).TryFormat(
                target[length..], out int written, default, CultureInfo.InvariantCulture);
            return length + written;
        }
        if (exponent >= count - 1)
        {
            text.CopyTo(target[length..]);
            length += count;
            target.Slice(length, exponent - count + 1).Fill((byte)'0');
            length += exponent - count + 1;
            ".0"u8.CopyTo(target[length..]);
            return length + 2;
        }
        if (exponent >= 0)
        {
            text[..(exponent + 1)].CopyTo(target[length..]);
            length += exponent + 1;
            target[length++] = (byte)'.';
            text[(exponent + 1)..].CopyTo(target[length..]);
            return length + count - exponent - 1;
        }
        target[length++] = (byte)'0';
        target[length++] = (byte)'.';
        target.Slice(length, -exponent - 1).Fill((byte)'0');
        length += -exponent - 1;
        text.CopyTo(target[length..]);
        return length + count;
    }

    /// <summary>
    /// Gets 10 to the <paramref name="power"/>.
    /// </summary>
    private static UInt128 UInt128Pow10(int power)
    {
        UInt128 result = 1;
        for (int index = 0; index < power; index++)
        {
            result *= 10;
        }
        return result;
    }

    /// <summary>
    /// Gets 5 to the <paramref name="power"/>.
    /// </summary>
    private static UInt128 UInt128Pow5(int power)
    {
        UInt128 result = 1;
        for (int index = 0; index < power; index++)
        {
            result *= 5;
        }
        return result;
    }

    /// <summary>
    /// Gets the most powers of 5 below the <paramref name="limit"/>.
    /// </summary>
    private static int Log5(UInt128 limit)
    {
        int power = 0;
        UInt128 value = 5;
        while (value < limit)
        {
            value *= 5;
            power++;
        }
        return power;
    }

    /// <summary>
    /// The significant digits of a float, and the decimal exponent of the last of them.
    /// </summary>
    private readonly struct Digits
    {
        private readonly ulong _value;

        private Digits(ulong value, int exponent)
        {
            _value = value;
            Exponent = exponent;
        }

        /// <summary>
        /// Gets the decimal exponent of the last digit.
        /// </summary>
        public int Exponent { get; }

        /// <summary>
        /// Gets the digits of the value times 10 to the exponent, without trailing zeros.
        /// </summary>
        public static Digits Of(ulong value, int exponent)
        {
            while (value % 10 == 0)
            {
                value /= 10;
                exponent++;
            }
            return new Digits(value, exponent);
        }

        /// <summary>
        /// Gets the digits of the nonzero <paramref name="value"/>.
        /// </summary>
        public static Digits OfInteger(ulong value)
        {
            return Of(value, 0);
        }

        /// <summary>
        /// Parses the digits of the .NET <paramref name="text"/> of a float. (ex: <c>-1.25E-07</c>)
        /// </summary>
        public static Digits Parse(ReadOnlySpan<char> text)
        {
            ulong value = 0;
            int exponent = 0;
            bool isAfterPoint = false;
            int index = 0;
            for (; index < text.Length; index++)
            {
                char c = text[index];
                if (c == '.')
                {
                    isAfterPoint = true;
                }
                else if (c >= '0' && c <= '9')
                {
                    value = value * 10 + (ulong)(c - '0');
                    exponent -= isAfterPoint ? 1 : 0;
                }
                else if (c == 'E' || c == 'e')
                {
                    break;
                }
            }
            if (index < text.Length)
            {
                exponent += int.Parse(
                    text[(index + 1)..],
                    NumberStyles.AllowLeadingSign,
                    CultureInfo.InvariantCulture);
            }
            return Of(value, exponent);
        }

        /// <summary>
        /// Writes the digits to the <paramref name="target"/>. Returns their count.
        /// </summary>
        public int Write(Span<byte> target)
        {
            _value.TryFormat(target, out int written, default, CultureInfo.InvariantCulture);
            return written;
        }
    }

    /// <summary>
    /// The scales that compare digits times 10 to an exponent with values times 2 to a shift.
    /// </summary>
    private readonly struct Scale
    {
        private readonly BigInteger _values;

        /// <summary>
        /// Creates the scale of digits times 10 to the exponent and values times 2 to the shift.
        /// </summary>
        public Scale(int exponent, int shift)
        {
            Digits = BigInteger.Pow(10, Math.Max(exponent, 0)) << Math.Max(-shift, 0);
            _values = BigInteger.Pow(10, Math.Max(-exponent, 0)) << Math.Max(shift, 0);
        }

        /// <summary>
        /// Gets the scale of the digits.
        /// </summary>
        public BigInteger Digits { get; }

        /// <summary>
        /// Gets the scaled <paramref name="value"/>.
        /// </summary>
        public BigInteger Of(BigInteger value)
        {
            return value * _values;
        }

        /// <summary>
        /// Compares the <paramref name="digits"/> with the <paramref name="value"/>, both scaled.
        /// </summary>
        public int Compare(BigInteger digits, BigInteger value)
        {
            return BigInteger.Compare(digits * Digits, Of(value));
        }

        /// <summary>
        /// Checks if the <paramref name="digits"/> are between the scaled bounds.
        /// </summary>
        /// <remarks>
        /// The digits may be at a bound only if <paramref name="isInclusive"/>.
        /// </remarks>
        public bool IsIn(BigInteger digits, BigInteger low, BigInteger high, bool isInclusive)
        {
            BigInteger scaled = digits * Digits;
            int fromLow = BigInteger.Compare(scaled, low);
            int toHigh = BigInteger.Compare(scaled, high);
            return isInclusive ? fromLow >= 0 && toHigh <= 0 : fromLow > 0 && toHigh < 0;
        }
    }
}
