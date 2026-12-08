using System;

namespace ProtoPacket;

/// <summary>
/// A time of day, in nanoseconds since midnight, which is less than a day.
/// </summary>
public readonly struct TimeOfDay : IEquatable<TimeOfDay>, IComparable<TimeOfDay>
{
    /// <summary>
    /// The nanoseconds in a day.
    /// </summary>
    public const ulong Day = 86_400_000_000_000;

    /// <summary>
    /// Creates a new time of day of the <paramref name="nanoseconds"/> since midnight.
    /// </summary>
    /// <exception cref="ArgumentOutOfRangeException">The nanoseconds are a day or more.</exception>
    public TimeOfDay(ulong nanoseconds)
    {
        ArgumentOutOfRangeException.ThrowIfGreaterThanOrEqual(nanoseconds, Day);
        Nanoseconds = nanoseconds;
    }

    /// <summary>
    /// Creates a new time of day of an hour, a minute, a second and a nanosecond.
    /// </summary>
    /// <exception cref="ArgumentOutOfRangeException">A part is out of its range.</exception>
    public TimeOfDay(int hour, int minute, int second, int nanosecond)
    {
        ArgumentOutOfRangeException.ThrowIfGreaterThanOrEqual((uint)hour, 24U, nameof(hour));
        ArgumentOutOfRangeException.ThrowIfGreaterThanOrEqual((uint)minute, 60U, nameof(minute));
        ArgumentOutOfRangeException.ThrowIfGreaterThanOrEqual((uint)second, 60U, nameof(second));
        ArgumentOutOfRangeException.ThrowIfGreaterThanOrEqual(
            (uint)nanosecond, 1_000_000_000U, nameof(nanosecond));
        ulong seconds = ((ulong)hour * 60 + (ulong)minute) * 60 + (ulong)second;
        Nanoseconds = seconds * 1_000_000_000 + (ulong)nanosecond;
    }

    /// <summary>
    /// Gets the nanoseconds since midnight.
    /// </summary>
    public ulong Nanoseconds { get; }

    /// <summary>
    /// Gets the hour, from 0 to 23.
    /// </summary>
    public int Hour => (int)(Nanoseconds / 3_600_000_000_000);

    /// <summary>
    /// Gets the minute of the hour, from 0 to 59.
    /// </summary>
    public int Minute => (int)(Nanoseconds / 60_000_000_000 % 60);

    /// <summary>
    /// Gets the second of the minute, from 0 to 59.
    /// </summary>
    public int Second => (int)(Nanoseconds / 1_000_000_000 % 60);

    /// <summary>
    /// Gets the nanosecond of the second, from 0 to 999,999,999.
    /// </summary>
    public int Nanosecond => (int)(Nanoseconds % 1_000_000_000);

    /// <summary>
    /// Checks if two times are equal.
    /// </summary>
    public static bool operator ==(TimeOfDay left, TimeOfDay right)
    {
        return left.Nanoseconds == right.Nanoseconds;
    }

    /// <summary>
    /// Checks if two times aren't equal.
    /// </summary>
    public static bool operator !=(TimeOfDay left, TimeOfDay right)
    {
        return left.Nanoseconds != right.Nanoseconds;
    }

    /// <summary>
    /// Checks if the <paramref name="left"/> time is before the <paramref name="right"/> one.
    /// </summary>
    public static bool operator <(TimeOfDay left, TimeOfDay right)
    {
        return left.Nanoseconds < right.Nanoseconds;
    }

    /// <summary>
    /// Checks if the <paramref name="left"/> time is at or before the <paramref name="right"/> one.
    /// </summary>
    public static bool operator <=(TimeOfDay left, TimeOfDay right)
    {
        return left.Nanoseconds <= right.Nanoseconds;
    }

    /// <summary>
    /// Checks if the <paramref name="left"/> time is after the <paramref name="right"/> one.
    /// </summary>
    public static bool operator >(TimeOfDay left, TimeOfDay right)
    {
        return left.Nanoseconds > right.Nanoseconds;
    }

    /// <summary>
    /// Checks if the <paramref name="left"/> time is at or after the <paramref name="right"/> one.
    /// </summary>
    public static bool operator >=(TimeOfDay left, TimeOfDay right)
    {
        return left.Nanoseconds >= right.Nanoseconds;
    }

    /// <summary>
    /// Creates the time of day of the <paramref name="time"/>.
    /// </summary>
    public static TimeOfDay FromTimeOnly(TimeOnly time)
    {
        return new TimeOfDay((ulong)time.Ticks * 100);
    }

    /// <summary>
    /// Gets the time of day as a <see cref="TimeOnly"/>.
    /// </summary>
    /// <remarks>
    /// The time is rounded down to a whole tick of 100 nanoseconds.
    /// </remarks>
    public TimeOnly ToTimeOnly()
    {
        return new TimeOnly((long)(Nanoseconds / 100));
    }

    /// <summary>
    /// Parses the ISO 8601 <paramref name="text"/> of a time of day. (ex: <c>09:30:00.25</c>)
    /// </summary>
    /// <exception cref="FormatException">The text isn't a time of day.</exception>
    public static TimeOfDay Parse(string text)
    {
        ArgumentNullException.ThrowIfNull(text);
        byte[] utf8 = System.Text.Encoding.UTF8.GetBytes(text);
        return Codecs.TimeOfDayText.Parse(utf8) is ulong nanoseconds
            ? new TimeOfDay(nanoseconds)
            : throw new FormatException("the text isn't an ISO 8601 time of day");
    }

    /// <inheritdoc/>
    public bool Equals(TimeOfDay other)
    {
        return Nanoseconds == other.Nanoseconds;
    }

    /// <inheritdoc/>
    public override bool Equals(object? obj)
    {
        return obj is TimeOfDay other && Equals(other);
    }

    /// <inheritdoc/>
    public override int GetHashCode()
    {
        return Nanoseconds.GetHashCode();
    }

    /// <inheritdoc/>
    public int CompareTo(TimeOfDay other)
    {
        return Nanoseconds.CompareTo(other.Nanoseconds);
    }

    /// <summary>
    /// Gets the ISO 8601 time, with a fraction of a second unless it is 0. (ex: <c>09:30:00.25</c>)
    /// </summary>
    public override string ToString()
    {
        return Codecs.TimeOfDayText.Format(Nanoseconds);
    }
}
