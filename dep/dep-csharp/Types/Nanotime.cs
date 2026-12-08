using System;

namespace ProtoPacket;

/// <summary>
/// A point in time, in nanoseconds since 1970-01-01T00:00:00Z.
/// </summary>
/// <param name="nanoseconds">The nanoseconds since 1970-01-01T00:00:00Z.</param>
public readonly struct Nanotime(long nanoseconds) : IEquatable<Nanotime>, IComparable<Nanotime>
{
    /// <summary>
    /// Gets the nanoseconds since 1970-01-01T00:00:00Z.
    /// </summary>
    public long Nanoseconds { get; } = nanoseconds;

    /// <summary>
    /// Checks if two values are equal.
    /// </summary>
    public static bool operator ==(Nanotime left, Nanotime right)
    {
        return left.Nanoseconds == right.Nanoseconds;
    }

    /// <summary>
    /// Checks if two values aren't equal.
    /// </summary>
    public static bool operator !=(Nanotime left, Nanotime right)
    {
        return left.Nanoseconds != right.Nanoseconds;
    }

    /// <summary>
    /// Checks if the <paramref name="left"/> value is less than the <paramref name="right"/> one.
    /// </summary>
    public static bool operator <(Nanotime left, Nanotime right)
    {
        return left.Nanoseconds < right.Nanoseconds;
    }

    /// <summary>
    /// Checks if the <paramref name="left"/> value is at most the <paramref name="right"/> one.
    /// </summary>
    public static bool operator <=(Nanotime left, Nanotime right)
    {
        return left.Nanoseconds <= right.Nanoseconds;
    }

    /// <summary>
    /// Checks if the <paramref name="left"/> value is more than the <paramref name="right"/> one.
    /// </summary>
    public static bool operator >(Nanotime left, Nanotime right)
    {
        return left.Nanoseconds > right.Nanoseconds;
    }

    /// <summary>
    /// Checks if the <paramref name="left"/> value is at least the <paramref name="right"/> one.
    /// </summary>
    public static bool operator >=(Nanotime left, Nanotime right)
    {
        return left.Nanoseconds >= right.Nanoseconds;
    }

    /// <summary>
    /// Creates the time of the <paramref name="time"/>.
    /// </summary>
    /// <exception cref="OverflowException">The time is out of range.</exception>
    public static Nanotime FromDateTimeOffset(DateTimeOffset time)
    {
        return new Nanotime(checked((time - DateTimeOffset.UnixEpoch).Ticks * 100));
    }

    /// <summary>
    /// Gets the time as a <see cref="DateTimeOffset"/>, in UTC.
    /// </summary>
    /// <remarks>
    /// The time is rounded toward 1970 to a whole tick of 100 nanoseconds.
    /// </remarks>
    /// <exception cref="ArgumentOutOfRangeException">The time is out of range.</exception>
    public DateTimeOffset ToDateTimeOffset()
    {
        return DateTimeOffset.UnixEpoch.AddTicks(Nanoseconds / 100);
    }

    /// <inheritdoc/>
    public bool Equals(Nanotime other)
    {
        return Nanoseconds == other.Nanoseconds;
    }

    /// <inheritdoc/>
    public override bool Equals(object? obj)
    {
        return obj is Nanotime other && Equals(other);
    }

    /// <inheritdoc/>
    public override int GetHashCode()
    {
        return Nanoseconds.GetHashCode();
    }

    /// <inheritdoc/>
    public int CompareTo(Nanotime other)
    {
        return Nanoseconds.CompareTo(other.Nanoseconds);
    }

    /// <summary>
    /// Gets the text of the nanoseconds since 1970-01-01T00:00:00Z.
    /// </summary>
    public override string ToString()
    {
        return Nanoseconds.ToString(System.Globalization.CultureInfo.InvariantCulture);
    }
}
