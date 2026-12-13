using System;
using System.Globalization;

namespace ProtoPacket;

/// <summary>
/// A probability from 0 to 1, kept as its bits, which are the probability times 255.
/// </summary>
/// <param name="bits">The bits, which are the probability times 255.</param>
public readonly struct Probability8(byte bits) : IEquatable<Probability8>, IComparable<Probability8>
{
    /// <summary>
    /// Gets the probability 0.
    /// </summary>
    public static Probability8 Zero => default;

    /// <summary>
    /// Gets the probability 1.
    /// </summary>
    public static Probability8 One => new Probability8(byte.MaxValue);

    /// <summary>
    /// Gets the bits, which are the probability times 255.
    /// </summary>
    public byte Bits { get; } = bits;

    /// <summary>
    /// Checks if two probabilities are equal.
    /// </summary>
    public static bool operator ==(Probability8 left, Probability8 right)
    {
        return left.Bits == right.Bits;
    }

    /// <summary>
    /// Checks if two probabilities aren't equal.
    /// </summary>
    public static bool operator !=(Probability8 left, Probability8 right)
    {
        return left.Bits != right.Bits;
    }

    /// <summary>
    /// Checks if the <paramref name="left"/> probability is less than the <paramref name="right"/> one.
    /// </summary>
    public static bool operator <(Probability8 left, Probability8 right)
    {
        return left.Bits < right.Bits;
    }

    /// <summary>
    /// Checks if the <paramref name="left"/> probability is at most the <paramref name="right"/> one.
    /// </summary>
    public static bool operator <=(Probability8 left, Probability8 right)
    {
        return left.Bits <= right.Bits;
    }

    /// <summary>
    /// Checks if the <paramref name="left"/> probability is more than the <paramref name="right"/> one.
    /// </summary>
    public static bool operator >(Probability8 left, Probability8 right)
    {
        return left.Bits > right.Bits;
    }

    /// <summary>
    /// Checks if the <paramref name="left"/> probability is at least the <paramref name="right"/> one.
    /// </summary>
    public static bool operator >=(Probability8 left, Probability8 right)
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
    public static Probability8 FromDouble(double value)
    {
        return new Probability8((byte)Probabilities.Scale(value, byte.MaxValue));
    }

    /// <summary>
    /// Gets the <c>double</c> nearest to the probability, which is read back as it.
    /// </summary>
    public double ToDouble()
    {
        return Bits / (double)byte.MaxValue;
    }

    /// <inheritdoc/>
    public bool Equals(Probability8 other)
    {
        return Bits == other.Bits;
    }

    /// <inheritdoc/>
    public override bool Equals(object? obj)
    {
        return obj is Probability8 other && Equals(other);
    }

    /// <inheritdoc/>
    public override int GetHashCode()
    {
        return Bits.GetHashCode();
    }

    /// <inheritdoc/>
    public int CompareTo(Probability8 other)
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
