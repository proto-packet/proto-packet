using System;
using System.Globalization;

namespace ProtoPacket.Codecs;

/// <summary>
/// The text of a <c>fixed&lt;P, S&gt;</c>, which has exactly <c>S</c> digits after the point. (ex: <c>12.50</c>)
/// </summary>
internal static class FixedText
{
    /// <summary>
    /// Gets the largest scaled integer of a decimal, which is <paramref name="precision"/> nines.
    /// </summary>
    /// <exception cref="InvalidOperationException">The precision isn't from the <paramref name="least"/> to the <paramref name="most"/>, or the scale is more.</exception>
    public static UInt128 MaxScaled(int precision, int scale, int least, int most)
    {
        if (precision < least || precision > most || scale < 0 || scale > precision)
        {
            throw new InvalidOperationException(
                $"fixed<{precision}, {scale}> needs a precision from {least} to {most} and a scale from 0 to it");
        }
        UInt128 max = UInt128.Zero;
        for (int digit = 0; digit < precision; digit++)
        {
            max = max * 10 + 9;
        }
        return max;
    }

    /// <summary>
    /// Gets the text of the decimal of the <paramref name="magnitude"/> and the sign, with the <paramref name="scale"/> of digits after the point.
    /// </summary>
    /// <remarks>
    /// <list type="bullet">
    /// <item>There is one <c>0</c> before the point when the decimal is less than 1. (ex: <c>-0.05</c>)</item>
    /// <item>A decimal without a scale has no point. (ex: <c>12</c>)</item>
    /// </list>
    /// </remarks>
    public static string Format(bool isNegative, UInt128 magnitude, int scale)
    {
        string digits = magnitude.ToString(CultureInfo.InvariantCulture).PadLeft(scale + 1, '0');
        string sign = isNegative ? "-" : "";
        if (scale == 0)
        {
            return $"{sign}{digits}";
        }
        int point = digits.Length - scale;
        return $"{sign}{digits[..point]}.{digits[point..]}";
    }

    /// <summary>
    /// Parses the text of a decimal with at most the <paramref name="scale"/> of digits after the point.
    /// </summary>
    /// <remarks>
    /// <list type="bullet">
    /// <item>The text is an optional <c>-</c>, digits, and then an optional <c>.</c> and digits.</item>
    /// <item>Nothing is rounded, so text with more digits after the point is rejected.</item>
    /// <item>The result is the sign and the scaled magnitude, if it is at most the <paramref name="max"/>.</item>
    /// </list>
    /// </remarks>
    public static bool TryParse(
        ReadOnlySpan<char> text, int scale, UInt128 max, out bool isNegative, out UInt128 magnitude)
    {
        isNegative = !text.IsEmpty && text[0] == '-';
        magnitude = UInt128.Zero;
        ReadOnlySpan<char> rest = isNegative ? text[1..] : text;
        int point = rest.IndexOf('.');
        ReadOnlySpan<char> integer = point < 0 ? rest : rest[..point];
        ReadOnlySpan<char> fraction = point < 0 ? [] : rest[(point + 1)..];
        if (integer.IsEmpty || (point >= 0 && (fraction.IsEmpty || fraction.Length > scale)))
        {
            return false;
        }
        foreach (char digit in integer)
        {
            if (!char.IsAsciiDigit(digit))
            {
                return false;
            }
            if (magnitude == UInt128.Zero && digit == '0')
            {
                continue;
            }
            uint value = (uint)(digit - '0');
            if (magnitude > (max - value) / 10)
            {
                return false;
            }
            magnitude = magnitude * 10 + value;
        }
        foreach (char digit in fraction)
        {
            if (!char.IsAsciiDigit(digit))
            {
                return false;
            }
            uint value = (uint)(digit - '0');
            if (magnitude > (max - value) / 10)
            {
                return false;
            }
            magnitude = magnitude * 10 + value;
        }
        for (int index = fraction.Length; index < scale; index++)
        {
            if (magnitude > max / 10)
            {
                return false;
            }
            magnitude *= 10;
        }
        return true;
    }
}
