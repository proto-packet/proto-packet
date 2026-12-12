using System;
using System.Numerics;

namespace ProtoPacket.Bench.Model;

/// <summary>
/// The checksum that every form folds the values of a dataset into, in the same order.
/// </summary>
/// <remarks>
/// A form that reads a wrong value fails the check that runs before the timing.
/// </remarks>
internal static class Checksum
{
    /// <summary>
    /// The start of every checksum.
    /// </summary>
    public const ulong Seed = 0xCBF2_9CE4_8422_2325;

    /// <summary>
    /// Folds the <paramref name="value"/> into the checksum <paramref name="h"/>.
    /// </summary>
    public static ulong Mix(ulong h, ulong value)
    {
        return BitOperations.RotateLeft(unchecked((h ^ value) * 0x0000_0100_0000_01B3), 23);
    }

    /// <summary>
    /// Folds the <paramref name="text"/> into the checksum <paramref name="h"/>: its length, its first char and its last char.
    /// </summary>
    /// <remarks>
    /// The chars in between aren't read, so the cost of getting to a string is timed, but not reading all of it.
    /// </remarks>
    public static ulong MixText(ulong h, string? text)
    {
        text ??= "";
        h = Mix(h, (ulong)text.Length);
        return text.Length == 0 ? h : Mix(h, ((ulong)text[0] << 8) | text[^1]);
    }

    /// <summary>
    /// Folds the optional <paramref name="value"/> into the checksum <paramref name="h"/>.
    /// </summary>
    public static ulong MixOption(ulong h, ulong? value)
    {
        return value is { } present ? Mix(Mix(h, 1), present) : Mix(h, 0);
    }

    /// <summary>
    /// Folds each optional value of the <paramref name="values"/> into the checksum <paramref name="h"/>.
    /// </summary>
    public static ulong MixOptions(ulong h, params ReadOnlySpan<uint?> values)
    {
        foreach (uint? value in values)
        {
            h = MixOption(h, value);
        }
        return h;
    }

    /// <summary>
    /// Folds the point into the checksum <paramref name="h"/>, by the bits of its floats.
    /// </summary>
    public static ulong MixPoint(ulong h, float x, float y, float z)
    {
        h = Mix(h, BitConverter.SingleToUInt32Bits(x));
        h = Mix(h, BitConverter.SingleToUInt32Bits(y));
        return Mix(h, BitConverter.SingleToUInt32Bits(z));
    }

    /// <summary>
    /// Gets the index of the element that the <c>read one</c> measurement reads, of a list of <paramref name="count"/> elements.
    /// </summary>
    /// <remarks>
    /// It is 9/10 of the way in, so a format that reads its elements in order goes past most of them.
    /// </remarks>
    public static int ReadIndex(int count)
    {
        return count * 9 / 10;
    }
}
