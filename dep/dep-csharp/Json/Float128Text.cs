using System;
using System.Globalization;
using System.Numerics;

namespace ProtoPacket.Codecs;

/// <summary>
/// The text of an <c>f128</c>, which is its shortest decimal that is read back as it.
/// </summary>
/// <remarks>
/// The math is exact, with integers of any size, so it is slow but never wrong.
/// </remarks>
internal static class Float128Text
{
    /// <summary>
    /// The most significant digits any float needs to be read back as itself.
    /// </summary>
    private const int MaxDigits = 36;

    /// <summary>
    /// The largest exponent of the first digit of a finite float.
    /// </summary>
    private const long MaxSciExponent = 4932;

    /// <summary>
    /// The exponent of the first digit below which a float is 0. (half of <c>2^-16494</c> is <c>3e-4966</c>)
    /// </summary>
    private const long MinSciExponent = -4967;

    /// <summary>
    /// Gets the text of the <paramref name="value"/>.
    /// </summary>
    /// <remarks>
    /// <list type="bullet">
    /// <item>A finite float is laid out like the text of an <c>f64</c> in JSON. (ex: <c>0.1</c>, <c>1.5e+300</c>)</item>
    /// <item>The NaN is <c>NaN</c>, and the infinities are <c>Infinity</c> and <c>-Infinity</c>.</item>
    /// </list>
    /// </remarks>
    public static string Format(Float128 value)
    {
        if (value.TryGetParts(out UInt128 significand, out int bitExponent))
        {
            return Shortest(value, significand, bitExponent).ToText();
        }
        if (value.IsNaN)
        {
            return "NaN";
        }
        return value.IsNegative ? "-Infinity" : "Infinity";
    }

    /// <summary>
    /// Parses the <paramref name="text"/> of a float, or gets <c>null</c> if it isn't one.
    /// </summary>
    public static Float128? Parse(ReadOnlySpan<char> text)
    {
        if (text.SequenceEqual("NaN"))
        {
            return Float128.NaN;
        }
        if (text.SequenceEqual("Infinity"))
        {
            return Float128.PositiveInfinity;
        }
        if (text.SequenceEqual("-Infinity"))
        {
            return Float128.NegativeInfinity;
        }
        return Decimal.Parse(text) is { } number ? FromDecimal(number) : null;
    }

    /// <summary>
    /// Gets the shortest decimal of the float of the <paramref name="significand"/> and the exponent.
    /// </summary>
    private static Decimal Shortest(Float128 value, UInt128 significand, int bitExponent)
    {
        bool isNegative = value.IsNegative;
        if (significand == UInt128.Zero)
        {
            return Decimal.Create(false, "", 0);
        }
        double top = 127 - (int)UInt128.LeadingZeroCount(significand) + bitExponent;
        long sciExponent = (long)Math.Floor(top * 0.301029995663981195213738894724493027);
        Decimal number = Decimal.Create(isNegative, "", 0);
        for (int length = 1; length <= MaxDigits; length++)
        {
            (BigInteger digits, long exponent) = RoundToDigits(
                significand, bitExponent, length, ref sciExponent);
            string text = digits.ToString(CultureInfo.InvariantCulture);
            number = Decimal.Create(isNegative, text, exponent);
            if (FromDecimal(number) == value)
            {
                break;
            }
        }
        return number;
    }

    /// <summary>
    /// Rounds the significand times 2 to the exponent to the <paramref name="length"/> of digits, with ties to even.
    /// </summary>
    /// <remarks>
    /// <list type="bullet">
    /// <item>The <paramref name="sciExponent"/> is a guess of the exponent of the first digit, which is fixed in place.</item>
    /// <item>The result is the digits and the exponent of 10 they are multiplied by.</item>
    /// </list>
    /// </remarks>
    private static (BigInteger Digits, long Exponent) RoundToDigits(
        UInt128 significand, int bitExponent, int length, ref long sciExponent)
    {
        BigInteger min = BigInteger.Pow(10, length - 1);
        BigInteger max = BigInteger.Pow(10, length);
        while (true)
        {
            long exponent = sciExponent - length + 1;
            (BigInteger numerator, BigInteger denominator) = Scaled(significand, bitExponent, -exponent);
            BigInteger digits = BigInteger.DivRem(numerator, denominator, out BigInteger rest);
            if (digits >= max)
            {
                sciExponent++;
            }
            else if (digits < min)
            {
                sciExponent--;
            }
            else
            {
                digits += IsRoundUp(rest, denominator, digits) ? 1 : 0;
                if (digits == max)
                {
                    sciExponent++;
                    return (min, exponent + 1);
                }
                return (digits, exponent);
            }
        }
    }

    /// <summary>
    /// Gets the significand times 2 to the exponent times 10 to the <paramref name="scale"/>, as a fraction.
    /// </summary>
    private static (BigInteger Numerator, BigInteger Denominator) Scaled(
        UInt128 significand, int bitExponent, long scale)
    {
        BigInteger numerator = significand;
        BigInteger denominator = BigInteger.One;
        if (bitExponent >= 0)
        {
            numerator <<= bitExponent;
        }
        else
        {
            denominator <<= -bitExponent;
        }
        if (scale >= 0)
        {
            numerator *= BigInteger.Pow(10, (int)scale);
        }
        else
        {
            denominator *= BigInteger.Pow(10, (int)-scale);
        }
        return (numerator, denominator);
    }

    /// <summary>
    /// Checks if the <paramref name="quotient"/> with the <paramref name="rest"/> of a division rounds up.
    /// </summary>
    /// <remarks>
    /// A tie rounds to the even quotient.
    /// </remarks>
    private static bool IsRoundUp(BigInteger rest, BigInteger denominator, BigInteger quotient)
    {
        int half = BigInteger.Compare(rest * 2, denominator);
        return half > 0 || (half == 0 && !quotient.IsEven);
    }

    /// <summary>
    /// Gets the float nearest to the <paramref name="number"/>, with ties to even.
    /// </summary>
    private static Float128 FromDecimal(Decimal number)
    {
        UInt128 sign = number.IsNegative ? UInt128.One << 127 : UInt128.Zero;
        UInt128 magnitude;
        if (number.IsZero || number.SciExponent < MinSciExponent)
        {
            magnitude = UInt128.Zero;
        }
        else if (number.SciExponent > MaxSciExponent)
        {
            magnitude = Float128.ExponentMask;
        }
        else
        {
            magnitude = NearestMagnitude(number);
        }
        return Float128.FromBitsNormalized(sign | magnitude);
    }

    /// <summary>
    /// Gets the bits of the magnitude nearest to the <paramref name="number"/>, which is in the range of a float.
    /// </summary>
    private static UInt128 NearestMagnitude(Decimal number)
    {
        BigInteger numerator = number.ToInteger();
        BigInteger denominator = BigInteger.One;
        if (number.Exponent >= 0)
        {
            numerator *= BigInteger.Pow(10, (int)number.Exponent);
        }
        else
        {
            denominator *= BigInteger.Pow(10, (int)-number.Exponent);
        }
        const int top = Float128.FractionBits;
        long bitExponent = numerator.GetBitLength() - denominator.GetBitLength() - top;
        while (true)
        {
            bitExponent = Math.Max(bitExponent, Float128.MinBitExponent);
            BigInteger shiftedNumerator = numerator;
            BigInteger shiftedDenominator = denominator;
            if (bitExponent >= 0)
            {
                shiftedDenominator <<= (int)bitExponent;
            }
            else
            {
                shiftedNumerator <<= (int)-bitExponent;
            }
            BigInteger quotient = BigInteger.DivRem(
                shiftedNumerator, shiftedDenominator, out BigInteger rest);
            if (!(quotient >> (top + 1)).IsZero)
            {
                bitExponent++;
            }
            else if ((quotient >> top).IsZero && bitExponent > Float128.MinBitExponent)
            {
                bitExponent--;
            }
            else
            {
                quotient += IsRoundUp(rest, shiftedDenominator, quotient) ? 1 : 0;
                return MagnitudeBits((UInt128)quotient, bitExponent);
            }
        }
    }

    /// <summary>
    /// Gets the bits of the magnitude of the <paramref name="significand"/> times 2 to the exponent.
    /// </summary>
    /// <remarks>
    /// <list type="bullet">
    /// <item>The significand is less than <c>2^113</c>, or is <c>2^113</c> from rounding up.</item>
    /// <item>A normal significand has its 113th bit, which adds 1 to the exponent bits.</item>
    /// </list>
    /// </remarks>
    private static UInt128 MagnitudeBits(UInt128 significand, long bitExponent)
    {
        long exponent = significand >> Float128.FractionBits != UInt128.Zero
            ? bitExponent - Float128.MinBitExponent
            : 0;
        UInt128 bits = ((UInt128)(ulong)exponent << Float128.FractionBits) + significand;
        return UInt128.Min(bits, Float128.ExponentMask);
    }

    /// <summary>
    /// A decimal number, which is its digits times 10 to its exponent.
    /// </summary>
    /// <remarks>
    /// The digits have no leading and no trailing zeros, so 0 has no digits.
    /// </remarks>
    private readonly struct Decimal
    {
        /// <summary>
        /// The most significant digits of a parsed number, since the math of more is slow.
        /// </summary>
        private const int MaxDigits = 1000;

        /// <summary>
        /// The largest exponent of a parsed number, which any larger one is clamped to.
        /// </summary>
        /// <remarks>
        /// No float type has a value near this, so a clamped number is still 0 or infinite.
        /// </remarks>
        private const long MaxExponent = 1_000_000;

        private readonly string _digits;

        private Decimal(bool isNegative, string digits, long exponent)
        {
            IsNegative = isNegative;
            _digits = digits;
            Exponent = exponent;
        }

        /// <summary>
        /// Checks if the number is negative.
        /// </summary>
        public bool IsNegative { get; }

        /// <summary>
        /// Gets the exponent of 10 that the digits are multiplied by.
        /// </summary>
        public long Exponent { get; }

        /// <summary>
        /// Checks if the number is 0.
        /// </summary>
        public bool IsZero => _digits.Length == 0;

        /// <summary>
        /// Gets the exponent of the first digit in scientific notation. (ex: 2 for <c>123</c>)
        /// </summary>
        public long SciExponent => Exponent + _digits.Length - 1;

        /// <summary>
        /// Creates the decimal of the ASCII <paramref name="digits"/> times 10 to the exponent.
        /// </summary>
        /// <remarks>
        /// The zeros at either end of the digits are removed.
        /// </remarks>
        public static Decimal Create(bool isNegative, string digits, long exponent)
        {
            string trimmed = digits.TrimStart('0');
            string significant = trimmed.TrimEnd('0');
            return new Decimal(isNegative, significant, exponent + trimmed.Length - significant.Length);
        }

        /// <summary>
        /// Parses the <paramref name="text"/> of a number, or gets <c>null</c> if it isn't one. (ex: <c>-1.25e-3</c>)
        /// </summary>
        /// <remarks>
        /// <list type="bullet">
        /// <item>The text is an optional <c>-</c>, digits, an optional <c>.</c> and digits, and an optional exponent.</item>
        /// <item>The exponent is an <c>e</c> or an <c>E</c>, an optional sign and digits.</item>
        /// <item>Text with more than 1000 significant digits is rejected.</item>
        /// </list>
        /// </remarks>
        public static Decimal? Parse(ReadOnlySpan<char> text)
        {
            bool isNegative = !text.IsEmpty && text[0] == '-';
            ReadOnlySpan<char> rest = isNegative ? text[1..] : text;
            ReadOnlySpan<char> integer = rest[..CountDigits(rest)];
            rest = rest[integer.Length..];
            if (integer.IsEmpty)
            {
                return null;
            }
            ReadOnlySpan<char> fraction = rest[..0];
            if (!rest.IsEmpty && rest[0] == '.')
            {
                fraction = rest[1..(1 + CountDigits(rest[1..]))];
                rest = rest[(1 + fraction.Length)..];
                if (fraction.IsEmpty)
                {
                    return null;
                }
            }
            if (ParseExponent(rest) is not long exponent)
            {
                return null;
            }
            string digits = string.Concat(integer, fraction);
            Decimal number = Create(isNegative, digits, exponent - fraction.Length);
            return number._digits.Length <= MaxDigits ? number : null;
        }

        /// <summary>
        /// Gets the digits as an integer.
        /// </summary>
        public BigInteger ToInteger()
        {
            return IsZero
                ? BigInteger.Zero
                : BigInteger.Parse(_digits, NumberStyles.None, CultureInfo.InvariantCulture);
        }

        /// <summary>
        /// Gets the text of the number, laid out like the text of an <c>f64</c> in JSON.
        /// </summary>
        /// <remarks>
        /// <list type="bullet">
        /// <item>A number with its first digit from <c>1e-5</c> to <c>1e15</c> has no exponent. (ex: <c>0.00125</c>)</item>
        /// <item>A whole number of those ends with <c>.0</c>, and so does 0. (ex: <c>1200.0</c>)</item>
        /// <item>Any other number has one digit before the point and an exponent. (ex: <c>1.5e+16</c>)</item>
        /// </list>
        /// </remarks>
        public string ToText()
        {
            string sign = IsNegative ? "-" : "";
            if (IsZero)
            {
                return $"{sign}0.0";
            }
            long sciExponent = SciExponent;
            if (sciExponent is >= -5 and <= 15)
            {
                if (Exponent >= 0)
                {
                    return $"{sign}{_digits}{new string('0', (int)Exponent)}.0";
                }
                if (sciExponent >= 0)
                {
                    int point = (int)sciExponent + 1;
                    return $"{sign}{_digits[..point]}.{_digits[point..]}";
                }
                return $"{sign}0.{new string('0', (int)(-sciExponent - 1))}{_digits}";
            }
            string rest = _digits.Length > 1 ? $".{_digits[1..]}" : "";
            char exponentSign = sciExponent >= 0 ? '+' : '-';
            string magnitude = Math.Abs(sciExponent).ToString(CultureInfo.InvariantCulture);
            return $"{sign}{_digits[0]}{rest}e{exponentSign}{magnitude}";
        }

        /// <summary>
        /// Counts the leading ASCII digits of the <paramref name="text"/>.
        /// </summary>
        private static int CountDigits(ReadOnlySpan<char> text)
        {
            int length = text.IndexOfAnyExceptInRange('0', '9');
            return length < 0 ? text.Length : length;
        }

        /// <summary>
        /// Parses the exponent in the <paramref name="text"/>, which is empty when there is none.
        /// </summary>
        /// <remarks>
        /// An exponent past the largest is clamped to it.
        /// </remarks>
        private static long? ParseExponent(ReadOnlySpan<char> text)
        {
            if (text.IsEmpty)
            {
                return 0;
            }
            if (text[0] != 'e' && text[0] != 'E')
            {
                return null;
            }
            text = text[1..];
            bool isNegative = !text.IsEmpty && text[0] == '-';
            if (!text.IsEmpty && (text[0] == '-' || text[0] == '+'))
            {
                text = text[1..];
            }
            ReadOnlySpan<char> digits = text[..CountDigits(text)];
            if (digits.IsEmpty || digits.Length != text.Length)
            {
                return null;
            }
            long exponent = 0;
            foreach (char digit in digits)
            {
                exponent = Math.Min(exponent * 10 + (digit - '0'), MaxExponent);
            }
            return isNegative ? -exponent : exponent;
        }
    }
}
