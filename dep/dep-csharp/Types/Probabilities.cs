using System;

namespace ProtoPacket;

/// <summary>
/// The conversions the probability types share.
/// </summary>
internal static class Probabilities
{
    /// <summary>
    /// Gets the bits nearest to the <paramref name="value"/>, of a probability whose bits are at most the <paramref name="max"/>.
    /// </summary>
    /// <remarks>
    /// <list type="bullet">
    /// <item>The value is clamped to 0 and 1, and NaN is 0.</item>
    /// <item>A tie rounds away from 0.</item>
    /// </list>
    /// </remarks>
    public static double Scale(double value, double max)
    {
        double clamped = double.IsNaN(value) ? 0 : Math.Clamp(value, 0, 1);
        return Math.Round(clamped * max, MidpointRounding.AwayFromZero);
    }
}
