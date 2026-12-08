using System;

namespace ProtoPacket;

/// <summary>
/// A calendar date, in days since 1970-01-01, on the proleptic Gregorian calendar.
/// </summary>
/// <param name="days">The days since 1970-01-01.</param>
public readonly struct Date(int days) : IEquatable<Date>, IComparable<Date>
{
    /// <summary>
    /// Gets the days since 1970-01-01.
    /// </summary>
    public int Days { get; } = days;

    /// <summary>
    /// Checks if two dates are equal.
    /// </summary>
    public static bool operator ==(Date left, Date right)
    {
        return left.Days == right.Days;
    }

    /// <summary>
    /// Checks if two dates aren't equal.
    /// </summary>
    public static bool operator !=(Date left, Date right)
    {
        return left.Days != right.Days;
    }

    /// <summary>
    /// Checks if the <paramref name="left"/> date is before the <paramref name="right"/> one.
    /// </summary>
    public static bool operator <(Date left, Date right)
    {
        return left.Days < right.Days;
    }

    /// <summary>
    /// Checks if the <paramref name="left"/> date is at or before the <paramref name="right"/> one.
    /// </summary>
    public static bool operator <=(Date left, Date right)
    {
        return left.Days <= right.Days;
    }

    /// <summary>
    /// Checks if the <paramref name="left"/> date is after the <paramref name="right"/> one.
    /// </summary>
    public static bool operator >(Date left, Date right)
    {
        return left.Days > right.Days;
    }

    /// <summary>
    /// Checks if the <paramref name="left"/> date is at or after the <paramref name="right"/> one.
    /// </summary>
    public static bool operator >=(Date left, Date right)
    {
        return left.Days >= right.Days;
    }

    /// <summary>
    /// Creates the date of the <paramref name="date"/>.
    /// </summary>
    public static Date FromDateOnly(DateOnly date)
    {
        return new Date(date.DayNumber - DateOnly.FromDateTime(DateTime.UnixEpoch).DayNumber);
    }

    /// <summary>
    /// Gets the date as a <see cref="DateOnly"/>.
    /// </summary>
    /// <exception cref="ArgumentOutOfRangeException">The date is out of range.</exception>
    public DateOnly ToDateOnly()
    {
        long dayNumber = (long)Days + DateOnly.FromDateTime(DateTime.UnixEpoch).DayNumber;
        if (dayNumber < DateOnly.MinValue.DayNumber || dayNumber > DateOnly.MaxValue.DayNumber)
        {
            throw new ArgumentOutOfRangeException(
                nameof(Days), "the date is out of the range of a DateOnly");
        }
        return DateOnly.FromDayNumber((int)dayNumber);
    }

    /// <summary>
    /// Parses the ISO 8601 calendar date <paramref name="text"/>. (ex: <c>2026-11-22</c>)
    /// </summary>
    /// <exception cref="FormatException">The text isn't the one text of a date.</exception>
    public static Date Parse(string text)
    {
        ArgumentNullException.ThrowIfNull(text);
        return Codecs.DateText.Parse(System.Text.Encoding.UTF8.GetBytes(text)) is int days
            ? new Date(days)
            : throw new FormatException("the text isn't an ISO 8601 calendar date");
    }

    /// <inheritdoc/>
    public bool Equals(Date other)
    {
        return Days == other.Days;
    }

    /// <inheritdoc/>
    public override bool Equals(object? obj)
    {
        return obj is Date other && Equals(other);
    }

    /// <inheritdoc/>
    public override int GetHashCode()
    {
        return Days;
    }

    /// <inheritdoc/>
    public int CompareTo(Date other)
    {
        return Days.CompareTo(other.Days);
    }

    /// <summary>
    /// Gets the ISO 8601 calendar date. (ex: <c>2026-11-22</c>)
    /// </summary>
    /// <remarks>
    /// A year before 0 or after 9999 has a sign and at least 4 digits. (ex: <c>-0001-01-01</c>)
    /// </remarks>
    public override string ToString()
    {
        return Codecs.DateText.Format(Days);
    }
}
