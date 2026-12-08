using System;

namespace ProtoPacket;

/// <summary>
/// A point in time, in microseconds since 1970-01-01T00:00:00Z.
/// </summary>
/// <param name="microseconds">The microseconds since 1970-01-01T00:00:00Z.</param>
public readonly struct Microtime(long microseconds) : IEquatable<Microtime>, IComparable<Microtime>
{
    /// <summary>
    /// Gets the microseconds since 1970-01-01T00:00:00Z.
    /// </summary>
    public long Microseconds { get; } = microseconds;

    /// <summary>
    /// Checks if two values are equal.
    /// </summary>
    public static bool operator ==(Microtime left, Microtime right)
    {
        return left.Microseconds == right.Microseconds;
    }

    /// <summary>
    /// Checks if two values aren't equal.
    /// </summary>
    public static bool operator !=(Microtime left, Microtime right)
    {
        return left.Microseconds != right.Microseconds;
    }

    /// <summary>
    /// Checks if the <paramref name="left"/> value is less than the <paramref name="right"/> one.
    /// </summary>
    public static bool operator <(Microtime left, Microtime right)
    {
        return left.Microseconds < right.Microseconds;
    }

    /// <summary>
    /// Checks if the <paramref name="left"/> value is at most the <paramref name="right"/> one.
    /// </summary>
    public static bool operator <=(Microtime left, Microtime right)
    {
        return left.Microseconds <= right.Microseconds;
    }

    /// <summary>
    /// Checks if the <paramref name="left"/> value is more than the <paramref name="right"/> one.
    /// </summary>
    public static bool operator >(Microtime left, Microtime right)
    {
        return left.Microseconds > right.Microseconds;
    }

    /// <summary>
    /// Checks if the <paramref name="left"/> value is at least the <paramref name="right"/> one.
    /// </summary>
    public static bool operator >=(Microtime left, Microtime right)
    {
        return left.Microseconds >= right.Microseconds;
    }

    /// <summary>
    /// Creates the time of the <paramref name="time"/>.
    /// </summary>
    /// <remarks>
    /// The time is rounded toward 1970 to a whole microsecond.
    /// </remarks>
    public static Microtime FromDateTimeOffset(DateTimeOffset time)
    {
        return new Microtime((time - DateTimeOffset.UnixEpoch).Ticks / 10);
    }

    /// <summary>
    /// Gets the time as a <see cref="DateTimeOffset"/>, in UTC.
    /// </summary>
    /// <exception cref="OverflowException">The time is out of the range of the ticks.</exception>
    /// <exception cref="ArgumentOutOfRangeException">The time is out of range.</exception>
    public DateTimeOffset ToDateTimeOffset()
    {
        return DateTimeOffset.UnixEpoch.AddTicks(checked(Microseconds * 10));
    }

    /// <inheritdoc/>
    public bool Equals(Microtime other)
    {
        return Microseconds == other.Microseconds;
    }

    /// <inheritdoc/>
    public override bool Equals(object? obj)
    {
        return obj is Microtime other && Equals(other);
    }

    /// <inheritdoc/>
    public override int GetHashCode()
    {
        return Microseconds.GetHashCode();
    }

    /// <inheritdoc/>
    public int CompareTo(Microtime other)
    {
        return Microseconds.CompareTo(other.Microseconds);
    }

    /// <summary>
    /// Gets the text of the microseconds since 1970-01-01T00:00:00Z.
    /// </summary>
    public override string ToString()
    {
        return Microseconds.ToString(System.Globalization.CultureInfo.InvariantCulture);
    }
}
