using System;

namespace ProtoPacket;

/// <summary>
/// A point in time, in milliseconds since 1970-01-01T00:00:00Z.
/// </summary>
/// <param name="milliseconds">The milliseconds since 1970-01-01T00:00:00Z.</param>
public readonly struct Millitime(long milliseconds) : IEquatable<Millitime>, IComparable<Millitime>
{
    /// <summary>
    /// Gets the milliseconds since 1970-01-01T00:00:00Z.
    /// </summary>
    public long Milliseconds { get; } = milliseconds;

    /// <summary>
    /// Checks if two values are equal.
    /// </summary>
    public static bool operator ==(Millitime left, Millitime right)
    {
        return left.Milliseconds == right.Milliseconds;
    }

    /// <summary>
    /// Checks if two values aren't equal.
    /// </summary>
    public static bool operator !=(Millitime left, Millitime right)
    {
        return left.Milliseconds != right.Milliseconds;
    }

    /// <summary>
    /// Checks if the <paramref name="left"/> value is less than the <paramref name="right"/> one.
    /// </summary>
    public static bool operator <(Millitime left, Millitime right)
    {
        return left.Milliseconds < right.Milliseconds;
    }

    /// <summary>
    /// Checks if the <paramref name="left"/> value is at most the <paramref name="right"/> one.
    /// </summary>
    public static bool operator <=(Millitime left, Millitime right)
    {
        return left.Milliseconds <= right.Milliseconds;
    }

    /// <summary>
    /// Checks if the <paramref name="left"/> value is more than the <paramref name="right"/> one.
    /// </summary>
    public static bool operator >(Millitime left, Millitime right)
    {
        return left.Milliseconds > right.Milliseconds;
    }

    /// <summary>
    /// Checks if the <paramref name="left"/> value is at least the <paramref name="right"/> one.
    /// </summary>
    public static bool operator >=(Millitime left, Millitime right)
    {
        return left.Milliseconds >= right.Milliseconds;
    }

    /// <summary>
    /// Creates the time of the <paramref name="time"/>.
    /// </summary>
    /// <remarks>
    /// The time is rounded toward 1970 to a whole millisecond.
    /// </remarks>
    public static Millitime FromDateTimeOffset(DateTimeOffset time)
    {
        return new Millitime((time - DateTimeOffset.UnixEpoch).Ticks / 10000);
    }

    /// <summary>
    /// Gets the time as a <see cref="DateTimeOffset"/>, in UTC.
    /// </summary>
    /// <exception cref="OverflowException">The time is out of the range of the ticks.</exception>
    /// <exception cref="ArgumentOutOfRangeException">The time is out of range.</exception>
    public DateTimeOffset ToDateTimeOffset()
    {
        return DateTimeOffset.UnixEpoch.AddTicks(checked(Milliseconds * 10000));
    }

    /// <inheritdoc/>
    public bool Equals(Millitime other)
    {
        return Milliseconds == other.Milliseconds;
    }

    /// <inheritdoc/>
    public override bool Equals(object? obj)
    {
        return obj is Millitime other && Equals(other);
    }

    /// <inheritdoc/>
    public override int GetHashCode()
    {
        return Milliseconds.GetHashCode();
    }

    /// <inheritdoc/>
    public int CompareTo(Millitime other)
    {
        return Milliseconds.CompareTo(other.Milliseconds);
    }

    /// <summary>
    /// Gets the text of the milliseconds since 1970-01-01T00:00:00Z.
    /// </summary>
    public override string ToString()
    {
        return Milliseconds.ToString(System.Globalization.CultureInfo.InvariantCulture);
    }
}
