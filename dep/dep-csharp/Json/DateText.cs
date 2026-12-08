using System;
using System.Globalization;

namespace ProtoPacket.Codecs;

/// <summary>
/// The ISO 8601 calendar date of days since 1970-01-01, on the proleptic Gregorian calendar.
/// </summary>
/// <remarks>
/// <list type="bullet">
/// <item>A year before 0 or after 9999 has a sign and at least 4 digits.</item>
/// <item>Each date has one text, and a reader takes only that one.</item>
/// </list>
/// </remarks>
public static class DateText
{
    /// <summary>
    /// Gets the text of the date of the <paramref name="days"/>.
    /// </summary>
    public static string Format(int days)
    {
        (long year, int month, int day) = CivilFromDays(days);
        string sign = year < 0 ? "-" : year > 9999 ? "+" : string.Empty;
        string digits = Math.Abs(year).ToString("D4", CultureInfo.InvariantCulture);
        return string.Create(CultureInfo.InvariantCulture, $"{sign}{digits}-{month:D2}-{day:D2}");
    }

    /// <summary>
    /// Gets the days of the UTF-8 date <paramref name="text"/>, or <c>null</c> if it is invalid.
    /// </summary>
    public static int? Parse(ReadOnlySpan<byte> text)
    {
        long sign = 0;
        if (!text.IsEmpty && (text[0] == (byte)'-' || text[0] == (byte)'+'))
        {
            sign = text[0] == (byte)'-' ? -1 : 1;
            text = text[1..];
        }
        int first = text.IndexOf((byte)'-');
        if (first < 0 || text.Length - first != 6 || text[first + 3] != (byte)'-')
        {
            return null;
        }
        ReadOnlySpan<byte> yearText = text[..first];
        bool isPadded = yearText.Length > 4 && yearText[0] == (byte)'0';
        if (yearText.Length < 4 || yearText.Length > 7 || isPadded)
        {
            return null;
        }
        long? year = Digits(yearText);
        long? month = Digits(text.Slice(first + 1, 2));
        long? day = Digits(text.Slice(first + 4, 2));
        if (year is null || month is null || day is null)
        {
            return null;
        }
        long signed = (sign == 0 ? 1 : sign) * year.Value;
        if ((sign != 0) == (signed >= 0 && signed <= 9999))
        {
            return null;
        }
        if (month < 1 || month > 12 || day < 1 || day > DaysInMonth(signed, (int)month.Value))
        {
            return null;
        }
        long days = DaysFromCivil(signed, (int)month.Value, (int)day.Value);
        return days >= int.MinValue && days <= int.MaxValue ? (int)days : null;
    }

    /// <summary>
    /// Parses the <paramref name="digits"/>, which are only ASCII digits.
    /// </summary>
    private static long? Digits(ReadOnlySpan<byte> digits)
    {
        long value = 0;
        foreach (byte c in digits)
        {
            if (c < (byte)'0' || c > (byte)'9')
            {
                return null;
            }
            value = value * 10 + (c - '0');
        }
        return value;
    }

    /// <summary>
    /// Gets the number of days in the <paramref name="month"/> of the <paramref name="year"/>.
    /// </summary>
    private static int DaysInMonth(long year, int month)
    {
        bool isLeap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
        return month switch
        {
            2 => isLeap ? 29 : 28,
            4 or 6 or 9 or 11 => 30,
            _ => 31,
        };
    }

    /// <summary>
    /// Gets the days since 1970-01-01 of the date. (Howard Hinnant's <c>days_from_civil</c>)
    /// </summary>
    private static long DaysFromCivil(long year, int month, int day)
    {
        year -= month <= 2 ? 1 : 0;
        long era = Math.DivRem(year, 400).Quotient - (year % 400 < 0 ? 1 : 0);
        long yearOfEra = year - era * 400;
        long dayOfYear = (153 * (month > 2 ? month - 3 : month + 9) + 2) / 5 + day - 1;
        long dayOfEra = yearOfEra * 365 + yearOfEra / 4 - yearOfEra / 100 + dayOfYear;
        return era * 146097 + dayOfEra - 719468;
    }

    /// <summary>
    /// Gets the year, the month and the day of the <paramref name="days"/>.
    /// </summary>
    /// <remarks>
    /// This is Howard Hinnant's <c>civil_from_days</c>.
    /// </remarks>
    private static (long Year, int Month, int Day) CivilFromDays(long days)
    {
        days += 719468;
        long era = Math.DivRem(days, 146097).Quotient - (days % 146097 < 0 ? 1 : 0);
        long dayOfEra = days - era * 146097;
        long yearOfEra = (dayOfEra - dayOfEra / 1460 + dayOfEra / 36524 - dayOfEra / 146096) / 365;
        long dayOfYear = dayOfEra - (365 * yearOfEra + yearOfEra / 4 - yearOfEra / 100);
        long shiftedMonth = (5 * dayOfYear + 2) / 153;
        int day = (int)(dayOfYear - (153 * shiftedMonth + 2) / 5 + 1);
        int month = (int)(shiftedMonth < 10 ? shiftedMonth + 3 : shiftedMonth - 9);
        long year = yearOfEra + era * 400 + (month <= 2 ? 1 : 0);
        return (year, month, day);
    }
}
