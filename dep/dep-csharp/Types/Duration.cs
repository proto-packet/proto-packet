using System;

namespace ProtoPacket;

/// <summary>
/// A span of time, in nanoseconds.
/// </summary>
/// <param name="nanoseconds">The nanoseconds.</param>
public readonly struct Duration(long nanoseconds) : IEquatable<Duration>, IComparable<Duration>
{
    /// <summary>
    /// Gets the nanoseconds.
    /// </summary>
    public long Nanoseconds { get; } = nanoseconds;

    /// <summary>
    /// Checks if two values are equal.
    /// </summary>
    public static bool operator ==(Duration left, Duration right)
    {
        return left.Nanoseconds == right.Nanoseconds;
    }

    /// <summary>
    /// Checks if two values aren't equal.
    /// </summary>
    public static bool operator !=(Duration left, Duration right)
    {
        return left.Nanoseconds != right.Nanoseconds;
    }

    /// <summary>
    /// Checks if the <paramref name="left"/> value is less than the <paramref name="right"/> one.
    /// </summary>
    public static bool operator <(Duration left, Duration right)
    {
        return left.Nanoseconds < right.Nanoseconds;
    }

    /// <summary>
    /// Checks if the <paramref name="left"/> value is at most the <paramref name="right"/> one.
    /// </summary>
    public static bool operator <=(Duration left, Duration right)
    {
        return left.Nanoseconds <= right.Nanoseconds;
    }

    /// <summary>
    /// Checks if the <paramref name="left"/> value is more than the <paramref name="right"/> one.
    /// </summary>
    public static bool operator >(Duration left, Duration right)
    {
        return left.Nanoseconds > right.Nanoseconds;
    }

    /// <summary>
    /// Checks if the <paramref name="left"/> value is at least the <paramref name="right"/> one.
    /// </summary>
    public static bool operator >=(Duration left, Duration right)
    {
        return left.Nanoseconds >= right.Nanoseconds;
    }

    /// <summary>
    /// Creates the duration of the <paramref name="duration"/>.
    /// </summary>
    /// <exception cref="OverflowException">The duration is out of range.</exception>
    public static Duration FromTimeSpan(TimeSpan duration)
    {
        return new Duration(checked(duration.Ticks * 100));
    }

    /// <summary>
    /// Gets the duration as a <see cref="TimeSpan"/>.
    /// </summary>
    /// <remarks>
    /// The duration is rounded toward 0 to a whole tick of 100 nanoseconds.
    /// </remarks>
    public TimeSpan ToTimeSpan()
    {
        return TimeSpan.FromTicks(Nanoseconds / 100);
    }

    /// <inheritdoc/>
    public bool Equals(Duration other)
    {
        return Nanoseconds == other.Nanoseconds;
    }

    /// <inheritdoc/>
    public override bool Equals(object? obj)
    {
        return obj is Duration other && Equals(other);
    }

    /// <inheritdoc/>
    public override int GetHashCode()
    {
        return Nanoseconds.GetHashCode();
    }

    /// <inheritdoc/>
    public int CompareTo(Duration other)
    {
        return Nanoseconds.CompareTo(other.Nanoseconds);
    }

    /// <summary>
    /// Gets the text of the nanoseconds.
    /// </summary>
    public override string ToString()
    {
        return Nanoseconds.ToString(System.Globalization.CultureInfo.InvariantCulture);
    }
}
