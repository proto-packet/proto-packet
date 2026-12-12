using System;
using System.Globalization;

namespace ProtoPacket;

/// <summary>
/// A probability from 0 to 1, kept as its bits, which are the probability times 65,535.
/// </summary>
/// <param name="bits">The bits, which are the probability times 65,535.</param>
public readonly struct Probability16(ushort bits) : IEquatable<Probability16>, IComparable<Probability16>
{
    /// <summary>
    /// Gets the probability 0.
    /// </summary>
    public static Probability16 Zero => default;

    /// <summary>
    /// Gets the probability 1.
    /// </summary>
    public static Probability16 One => new Probability16(ushort.MaxValue);

    /// <summary>
    /// Gets the bits, which are the probability times 65,535.
    /// </summary>
    public ushort Bits { get; } = bits;

    /// <summary>
    /// Checks if two probabilities are equal.
    /// </summary>
    public static bool operator ==(Probability16 left, Probability16 right)
    {
        return left.Bits == right.Bits;
    }

    /// <summary>
    /// Checks if two probabilities aren't equal.
    /// </summary>
    public static bool operator !=(Probability16 left, Probability16 right)
    {
        return left.Bits != right.Bits;
    }

    /// <summary>
    /// Checks if the <paramref name="left"/> probability is less than the <paramref name="right"/> one.
    /// </summary>
    public static bool operator <(Probability16 left, Probability16 right)
    {
        return left.Bits < right.Bits;
    }

    /// <summary>
    /// Checks if the <paramref name="left"/> probability is at most the <paramref name="right"/> one.
    /// </summary>
    public static bool operator <=(Probability16 left, Probability16 right)
    {
        return left.Bits <= right.Bits;
    }

    /// <summary>
    /// Checks if the <paramref name="left"/> probability is more than the <paramref name="right"/> one.
    /// </summary>
    public static bool operator >(Probability16 left, Probability16 right)
    {
        return left.Bits > right.Bits;
    }

    /// <summary>
    /// Checks if the <paramref name="left"/> probability is at least the <paramref name="right"/> one.
    /// </summary>
    public static bool operator >=(Probability16 left, Probability16 right)
    {
        return left.Bits >= right.Bits;
    }

    /// <summary>
    /// Creates the probability nearest to the <paramref name="value"/>.
    /// </summary>
    /// <remarks>
    /// <list type="bullet">
    /// <item>The value is clamped to 0 and 1, and NaN is 0.</item>
    /// <item>A tie rounds away from 0.</item>
    /// </list>
    /// </remarks>
    public static Probability16 FromDouble(double value)
    {
        return new Probability16((ushort)Probabilities.Scale(value, ushort.MaxValue));
    }

    /// <summary>
    /// Gets the <c>double</c> nearest to the probability, which is read back as it.
    /// </summary>
    public double ToDouble()
    {
        return Bits / (double)ushort.MaxValue;
    }

    /// <inheritdoc/>
    public bool Equals(Probability16 other)
    {
        return Bits == other.Bits;
    }

    /// <inheritdoc/>
    public override bool Equals(object? obj)
    {
        return obj is Probability16 other && Equals(other);
    }

    /// <inheritdoc/>
    public override int GetHashCode()
    {
        return Bits.GetHashCode();
    }

    /// <inheritdoc/>
    public int CompareTo(Probability16 other)
    {
        return Bits.CompareTo(other.Bits);
    }

    /// <summary>
    /// Gets the text of the probability's <c>double</c>.
    /// </summary>
    public override string ToString()
    {
        return ToDouble().ToString(CultureInfo.InvariantCulture);
    }
}
