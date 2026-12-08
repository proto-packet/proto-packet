using System;

namespace ProtoPacket.Codecs;

/// <summary>
/// The checks of encoded bytes.
/// </summary>
public static class Check
{
    /// <summary>
    /// Checks the <paramref name="bytes"/> are exactly the <paramref name="size"/> of the value.
    /// </summary>
    /// <exception cref="PacketException">The bytes are shorter or longer.</exception>
    public static void Exact(ReadOnlySpan<byte> bytes, int size)
    {
        if (bytes.Length != size)
        {
            throw bytes.Length < size
                ? PacketException.TooShort(size, bytes.Length)
                : PacketException.TooLong(size, bytes.Length);
        }
    }

    /// <summary>
    /// Checks the <paramref name="bytes"/> are at least the <paramref name="size"/>.
    /// </summary>
    /// <exception cref="PacketException">The bytes are shorter.</exception>
    public static void AtLeast(ReadOnlySpan<byte> bytes, int size)
    {
        if (bytes.Length < size)
        {
            throw PacketException.TooShort(size, bytes.Length);
        }
    }

    /// <summary>
    /// Checks the unused bits of the <paramref name="value"/> are 0.
    /// </summary>
    /// <exception cref="PacketException">A bit that isn't used is 1.</exception>
    public static void UnusedBits(byte value, int used)
    {
        if (value >> used != 0)
        {
            throw new PacketException(PacketError.InvalidBitPadding);
        }
    }

    /// <summary>
    /// Checks the <paramref name="bytes"/> of an absent value are zeros, or empty if variable-size.
    /// </summary>
    /// <exception cref="PacketException">The bytes aren't those of an absent value.</exception>
    public static void Absent(ReadOnlySpan<byte> bytes, int size)
    {
        if (size == Codec.VariableSize ? !bytes.IsEmpty : bytes.ContainsAnyExcept((byte)0))
        {
            throw new PacketException(PacketError.InvalidOptional);
        }
    }

    /// <summary>
    /// Checks the <paramref name="bit"/> of the <paramref name="value"/> of an absent bool is 0.
    /// </summary>
    /// <exception cref="PacketException">The bit is 1.</exception>
    public static void AbsentBit(byte value, int bit)
    {
        if ((value & (1 << bit)) != 0)
        {
            throw new PacketException(PacketError.InvalidOptional);
        }
    }
}
