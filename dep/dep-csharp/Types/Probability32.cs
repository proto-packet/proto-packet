using System;
using System.Globalization;

namespace ProtoPacket;

/// <summary>
/// A probability from 0 to 1, kept as its bits, which are the probability times 4,294,967,295.
/// </summary>
/// <param name="bits">The bits, which are the probability times 4,294,967,295.</param>
public readonly struct Probability32(uint bits) : IEquatable<Probability32>, IComparable<Probability32>
{
    /// <summary>
    /// Gets the probability 0.
    /// </summary>
    public static Probability32 Zero => default;

    /// <summary>
    /// Gets the probability 1.
    /// </summary>
    public static Probability32 One => new Probability32(uint.MaxValue);

    /// <summary>
    /// Gets the bits, which are the probability times 4,294,967,295.
    /// </summary>
    public uint Bits { get; } = bits;

    /// <summary>
    /// Checks if two probabilities are equal.
    /// </summary>
    public static bool operator ==(Probability32 left, Probability32 right)
    {
        return left.Bits == right.Bits;
    }

    /// <summary>
    /// Checks if two probabilities aren't equal.
    /// </summary>
    public static bool operator !=(Probability32 left, Probability32 right)
    {
        return left.Bits != right.Bits;
    }

    /// <summary>
    /// Checks if the <paramref name="left"/> probability is less than the <paramref name="right"/> one.
    /// </summary>
    public static bool operator <(Probability32 left, Probability32 right)
    {
        return left.Bits < right.Bits;
    }

    /// <summary>
    /// Checks if the <paramref name="left"/> probability is at most the <paramref name="right"/> one.
    /// </summary>
    public static bool operator <=(Probability32 left, Probability32 right)
    {
        return left.Bits <= right.Bits;
    }

    /// <summary>
    /// Checks if the <paramref name="left"/> probability is more than the <paramref name="right"/> one.
    /// </summary>
    public static bool operator >(Probability32 left, Probability32 right)
    {
        return left.Bits > right.Bits;
    }

    /// <summary>
    /// Checks if the <paramref name="left"/> probability is at least the <paramref name="right"/> one.
    /// </summary>
    public static bool operator >=(Probability32 left, Probability32 right)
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
    public static Probability32 FromDouble(double value)
    {
        return new Probability32((uint)Probabilities.Scale(value, uint.MaxValue));
    }

    /// <summary>
    /// Gets the <c>double</c> nearest to the probability, which is read back as it.
    /// </summary>
    public double ToDouble()
    {
        return Bits / (double)uint.MaxValue;
    }

    /// <inheritdoc/>
    public bool Equals(Probability32 other)
    {
        return Bits == other.Bits;
    }

    /// <inheritdoc/>
    public override bool Equals(object? obj)
    {
        return obj is Probability32 other && Equals(other);
    }

    /// <inheritdoc/>
    public override int GetHashCode()
    {
        return Bits.GetHashCode();
    }

    /// <inheritdoc/>
    public int CompareTo(Probability32 other)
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
