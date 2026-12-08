using System;
using System.Globalization;

namespace ProtoPacket.Codecs;

/// <summary>
/// The ISO 8601 text of a time of day. (ex: <c>09:30:00</c> or <c>09:30:00.25</c>)
/// </summary>
/// <remarks>
/// <list type="bullet">
/// <item>The fraction of a second has no trailing zeros, and is left out when it is 0.</item>
/// <item>A reader takes a fraction of 1 to 9 digits.</item>
/// </list>
/// </remarks>
public static class TimeOfDayText
{
    /// <summary>
    /// Gets the text of the time of the <paramref name="nanoseconds"/> since midnight.
    /// </summary>
    public static string Format(ulong nanoseconds)
    {
        ulong seconds = nanoseconds / 1_000_000_000;
        ulong fraction = nanoseconds % 1_000_000_000;
        string time = string.Create(
            CultureInfo.InvariantCulture,
            $"{seconds / 3600:D2}:{seconds / 60 % 60:D2}:{seconds % 60:D2}");
        if (fraction == 0)
        {
            return time;
        }
        string digits = fraction.ToString("D9", CultureInfo.InvariantCulture).TrimEnd('0');
        return time + "." + digits;
    }

    /// <summary>
    /// Gets the nanoseconds of the UTF-8 <paramref name="text"/>, or <c>null</c> if it is invalid.
    /// </summary>
    public static ulong? Parse(ReadOnlySpan<byte> text)
    {
        ReadOnlySpan<byte> fraction = [];
        int point = text.IndexOf((byte)'.');
        if (point >= 0)
        {
            fraction = text[(point + 1)..];
            text = text[..point];
            if (fraction.IsEmpty || fraction.Length > 9)
            {
                return null;
            }
        }
        if (text.Length != 8 || text[2] != (byte)':' || text[5] != (byte)':')
        {
            return null;
        }
        ulong? hour = Digits(text[..2]);
        ulong? minute = Digits(text.Slice(3, 2));
        ulong? second = Digits(text.Slice(6, 2));
        ulong? nanosecond = Digits(fraction);
        if (hour is null || minute is null || second is null || nanosecond is null)
        {
            return null;
        }
        if (hour >= 24 || minute >= 60 || second >= 60)
        {
            return null;
        }
        for (int index = fraction.Length; index < 9; index++)
        {
            nanosecond *= 10;
        }
        return ((hour * 60 + minute) * 60 + second) * 1_000_000_000 + nanosecond;
    }

    /// <summary>
    /// Parses the <paramref name="digits"/>, which are only ASCII digits.
    /// </summary>
    private static ulong? Digits(ReadOnlySpan<byte> digits)
    {
        ulong value = 0;
        foreach (byte c in digits)
        {
            if (c < (byte)'0' || c > (byte)'9')
            {
                return null;
            }
            value = value * 10 + (ulong)(c - '0');
        }
        return value;
    }
}
