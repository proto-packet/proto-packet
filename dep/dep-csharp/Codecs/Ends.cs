using System;
using System.Buffers.Binary;

namespace ProtoPacket.Codecs;

/// <summary>
/// The end list of variable-size values, which is stored before the values.
/// </summary>
/// <remarks>
/// <list type="bullet">
/// <item>There is an end for each value but the last, which ends where the bytes end.</item>
/// <item>Each end is a little-endian <c>u32</c>, counted from the start of the end list.</item>
/// </list>
/// </remarks>
public static class Ends
{
    /// <summary>
    /// Validates the end list of the <paramref name="count"/> of values that the bytes start with.
    /// </summary>
    /// <remarks>
    /// <list type="bullet">
    /// <item>The ends never decrease, and the first is at or after the end list.</item>
    /// <item>The last end is at most the length of the bytes.</item>
    /// </list>
    /// </remarks>
    /// <exception cref="PacketException">The end list isn't valid.</exception>
    public static void Validate(ReadOnlySpan<byte> bytes, int count)
    {
        int size = Size(count);
        if (bytes.Length < size)
        {
            throw PacketException.TooShort(size, bytes.Length);
        }
        uint start = (uint)size;
        for (int offset = 0; offset < size; offset += Codec.EndSize)
        {
            uint end = BinaryPrimitives.ReadUInt32LittleEndian(bytes.Slice(offset));
            if (end < start || end > (uint)bytes.Length)
            {
                throw new PacketException(PacketError.InvalidEnd);
            }
            start = end;
        }
    }

    /// <summary>
    /// Gets the value at the <paramref name="index"/> of the values after a valid end list.
    /// </summary>
    /// <remarks>
    /// The <paramref name="bytes"/> start with the end list. (see <see cref="Validate"/>)
    /// </remarks>
    public static ReadOnlySpan<byte> Value(ReadOnlySpan<byte> bytes, int count, int index)
    {
        int start = index == 0 ? Size(count) : End(bytes, index - 1);
        int end = index + 1 == count ? bytes.Length : End(bytes, index);
        return bytes[start..end];
    }

    /// <summary>
    /// Gets the value at the <paramref name="index"/> of the values after a valid end list.
    /// </summary>
    /// <remarks>
    /// The <paramref name="bytes"/> start with the end list. (see <see cref="Validate"/>)
    /// </remarks>
    public static ReadOnlyMemory<byte> Slice(ReadOnlyMemory<byte> bytes, int count, int index)
    {
        (int start, int end) = Range(bytes.Span, count, index);
        return bytes[start..end];
    }

    /// <summary>
    /// Gets the start and the end of the value at the <paramref name="index"/>, after a valid end list.
    /// </summary>
    public static (int Start, int End) Range(ReadOnlySpan<byte> bytes, int count, int index)
    {
        int start = index == 0 ? Size(count) : End(bytes, index - 1);
        int end = index + 1 == count ? bytes.Length : End(bytes, index);
        return (start, end);
    }

    /// <summary>
    /// Gets the size of the end list of the <paramref name="count"/> of values.
    /// </summary>
    /// <exception cref="PacketException">The end list would be larger than an array.</exception>
    public static int Size(int count)
    {
        long size = (long)Codec.EndSize * Math.Max(count - 1, 0);
        if (size > Array.MaxLength)
        {
            throw new PacketException(PacketError.TooLarge);
        }
        return (int)size;
    }

    /// <summary>
    /// Gets the end at the <paramref name="index"/> of the end list.
    /// </summary>
    private static int End(ReadOnlySpan<byte> bytes, int index)
    {
        return (int)BinaryPrimitives.ReadUInt32LittleEndian(bytes.Slice(Codec.EndSize * index));
    }
}
