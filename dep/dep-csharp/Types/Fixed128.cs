using System;
using System.Globalization;
using ProtoPacket.Codecs;

namespace ProtoPacket;

/// <summary>
/// A decimal of <c>P</c> digits, <c>S</c> of them after the point, kept as an <c>Int128</c> times <c>10^S</c>.
/// </summary>
/// <remarks>
/// <list type="bullet">
/// <item>It is the type of a <c>fixed&lt;P, S&gt;</c> of more than 18 digits.</item>
/// <item>So <c>P</c> is from 19 to 38, and <c>S</c> is from 0 to <c>P</c>.</item>
/// <item>The scaled integer has at most <c>P</c> digits, so it is from <c>-(10^P - 1)</c> to <c>10^P - 1</c>.</item>
/// <item>It is ordered by number.</item>
/// </list>
/// </remarks>
/// <typeparam name="TPrecision">The digit type of the precision <c>P</c>. (ex: <c>Digits&lt;Digit3, Digit8&gt;</c>)</typeparam>
/// <typeparam name="TScale">The digit type of the scale <c>S</c>. (ex: <c>Digit2</c>)</typeparam>
public readonly struct Fixed128<TPrecision, TScale>
    : IEquatable<Fixed128<TPrecision, TScale>>, IComparable<Fixed128<TPrecision, TScale>>
    where TPrecision : IArrayLength
    where TScale : IArrayLength
{
    private Fixed128(Int128 scaled)
    {
        Scaled = scaled;
    }

    /// <summary>
    /// Gets the largest scaled integer, which is <c>P</c> nines.
    /// </summary>
    /// <exception cref="TypeInitializationException">The precision or the scale is out of range.</exception>
    public static Int128 MaxScaled { get; } = (Int128)FixedText.MaxScaled(
        TPrecision.Length, TScale.Length, 19, 38);

    /// <summary>
    /// Gets the precision <c>P</c>, which is the most digits.
    /// </summary>
    public static int Precision => TPrecision.Length;

    /// <summary>
    /// Gets the scale <c>S</c>, which is the digits after the point.
    /// </summary>
    public static int Scale => TScale.Length;

    /// <summary>
    /// Gets the decimal 0.
    /// </summary>
    public static Fixed128<TPrecision, TScale> Zero => default;

    /// <summary>
    /// Gets the scaled integer, which is the decimal times <c>10^S</c>.
    /// </summary>
    public Int128 Scaled { get; }

    /// <summary>
    /// Checks if two decimals are equal.
    /// </summary>
    public static bool operator ==(Fixed128<TPrecision, TScale> left, Fixed128<TPrecision, TScale> right)
    {
        return left.Scaled == right.Scaled;
    }

    /// <summary>
    /// Checks if two decimals aren't equal.
    /// </summary>
    public static bool operator !=(Fixed128<TPrecision, TScale> left, Fixed128<TPrecision, TScale> right)
    {
        return left.Scaled != right.Scaled;
    }

    /// <summary>
    /// Checks if the <paramref name="left"/> decimal is less than the <paramref name="right"/> one.
    /// </summary>
    public static bool operator <(Fixed128<TPrecision, TScale> left, Fixed128<TPrecision, TScale> right)
    {
        return left.Scaled < right.Scaled;
    }

    /// <summary>
    /// Checks if the <paramref name="left"/> decimal is at most the <paramref name="right"/> one.
    /// </summary>
    public static bool operator <=(Fixed128<TPrecision, TScale> left, Fixed128<TPrecision, TScale> right)
    {
        return left.Scaled <= right.Scaled;
    }

    /// <summary>
    /// Checks if the <paramref name="left"/> decimal is more than the <paramref name="right"/> one.
    /// </summary>
    public static bool operator >(Fixed128<TPrecision, TScale> left, Fixed128<TPrecision, TScale> right)
    {
        return left.Scaled > right.Scaled;
    }

    /// <summary>
    /// Checks if the <paramref name="left"/> decimal is at least the <paramref name="right"/> one.
    /// </summary>
    public static bool operator >=(Fixed128<TPrecision, TScale> left, Fixed128<TPrecision, TScale> right)
    {
        return left.Scaled >= right.Scaled;
    }

    /// <summary>
    /// Checks if the <paramref name="scaled"/> integer has at most <c>P</c> digits.
    /// </summary>
    public static bool IsValidScaled(Int128 scaled)
    {
        return scaled >= -MaxScaled && scaled <= MaxScaled;
    }

    /// <summary>
    /// Creates the decimal of the <paramref name="scaled"/> integer divided by <c>10^S</c>.
    /// </summary>
    /// <exception cref="ArgumentOutOfRangeException">The scaled integer has more than <c>P</c> digits.</exception>
    public static Fixed128<TPrecision, TScale> FromScaled(Int128 scaled)
    {
        if (!IsValidScaled(scaled))
        {
            throw new ArgumentOutOfRangeException(nameof(scaled), scaled, "more digits than the precision");
        }
        return new Fixed128<TPrecision, TScale>(scaled);
    }

    /// <summary>
    /// Parses the decimal <paramref name="text"/>, which has at most <c>S</c> digits after the point.
    /// </summary>
    /// <remarks>
    /// <list type="bullet">
    /// <item>The text is an optional <c>-</c>, digits, and then an optional <c>.</c> and digits.</item>
    /// <item>Nothing is rounded, so text with more digits after the point is rejected.</item>
    /// </list>
    /// </remarks>
    /// <exception cref="FormatException">The text isn't a decimal of the type.</exception>
    public static Fixed128<TPrecision, TScale> Parse(string text)
    {
        return TryParse(text, out Fixed128<TPrecision, TScale> value)
            ? value
            : throw new FormatException($"the text isn't a fixed<{Precision}, {Scale}>");
    }

    /// <summary>
    /// Parses the decimal <paramref name="text"/>, like <see cref="Parse"/>.
    /// </summary>
    /// <returns><c>false</c> if the text isn't a decimal of the type.</returns>
    public static bool TryParse(string text, out Fixed128<TPrecision, TScale> value)
    {
        ArgumentNullException.ThrowIfNull(text);
        value = default;
        if (!FixedText.TryParse(text, Scale, (UInt128)MaxScaled, out bool isNegative, out UInt128 magnitude))
        {
            return false;
        }
        value = new Fixed128<TPrecision, TScale>(isNegative ? -(Int128)magnitude : (Int128)magnitude);
        return true;
    }

    /// <summary>
    /// Gets the <c>double</c> nearest to the decimal.
    /// </summary>
    public double ToDouble()
    {
        return double.Parse(ToString(), NumberStyles.Float, CultureInfo.InvariantCulture);
    }

    /// <inheritdoc/>
    public bool Equals(Fixed128<TPrecision, TScale> other)
    {
        return Scaled == other.Scaled;
    }

    /// <inheritdoc/>
    public override bool Equals(object? obj)
    {
        return obj is Fixed128<TPrecision, TScale> other && Equals(other);
    }

    /// <inheritdoc/>
    public override int GetHashCode()
    {
        return Scaled.GetHashCode();
    }

    /// <inheritdoc/>
    public int CompareTo(Fixed128<TPrecision, TScale> other)
    {
        return Scaled.CompareTo(other.Scaled);
    }

    /// <summary>
    /// Gets the text of the decimal, with exactly <c>S</c> digits after the point. (ex: <c>12.50</c>)
    /// </summary>
    public override string ToString()
    {
        return FixedText.Format(Scaled < 0, (UInt128)Int128.Abs(Scaled), Scale);
    }
}
