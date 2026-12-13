using System;
using System.Buffers.Binary;

namespace ProtoPacket.Codecs;

/// <summary>
/// The setters of the fields of an encoded struct, which leave the bytes of the struct with the field set.
/// </summary>
/// <remarks>
/// <list type="bullet">
/// <item>A field in whole bytes or a bit is set in place, since its size can't change.</item>
/// <item>A field of the tail is spliced in, and the ends after it are moved.</item>
/// <item>A value is written like a field of a struct at the top, one level below it.</item>
/// </list>
/// </remarks>
public static class Structs
{
    /// <summary>
    /// Writes the fixed-size <paramref name="value"/> over the <paramref name="target"/>, which is its size.
    /// </summary>
    /// <exception cref="PacketException">The value can't be encoded.</exception>
    public static void SetValue<T, TCodec>(Span<byte> target, T value)
        where TCodec : IEncoder<T>
    {
        PacketWriter writer = new PacketWriter(target.Length);
        try
        {
            TCodec.Write(ref writer, value, Codec.Below(Codec.MaxLevels));
            Check.Exact(writer.Written, target.Length);
            writer.Written.CopyTo(target);
        }
        finally
        {
            writer.Dispose();
        }
    }

    /// <summary>
    /// Sets the <paramref name="bit"/> of the byte at the <paramref name="offset"/> to the <paramref name="value"/>.
    /// </summary>
    public static void SetBit(Span<byte> bytes, int offset, int bit, bool value)
    {
        int mask = 1 << bit;
        bytes[offset] = (byte)(value ? bytes[offset] | mask : bytes[offset] & ~mask);
    }

    /// <summary>
    /// Sets the entry at the <paramref name="index"/> of the tail to the <paramref name="value"/>.
    /// </summary>
    /// <remarks>
    /// The end list of the <paramref name="count"/> of entries is at the <paramref name="ends"/>.
    /// </remarks>
    /// <exception cref="PacketException">The value can't be encoded.</exception>
    public static void SetEntry<T, TCodec>(
        ref byte[] bytes, int ends, int count, int index, T value)
        where TCodec : IEncoder<T>
    {
        PacketWriter writer = new PacketWriter(PacketWriter.DefaultCapacity);
        try
        {
            TCodec.Write(ref writer, value, Codec.Below(Codec.MaxLevels));
            Splice(ref bytes, ends, count, index, writer.Written);
        }
        finally
        {
            writer.Dispose();
        }
    }

    /// <summary>
    /// Gets the entry at the <paramref name="index"/> of the tail.
    /// </summary>
    /// <remarks>
    /// The end list of the <paramref name="count"/> of entries is at the <paramref name="ends"/>.
    /// </remarks>
    public static ReadOnlySpan<byte> Entry(byte[] bytes, int ends, int count, int index)
    {
        return Ends.Value(bytes.AsSpan(ends), count, index);
    }

    /// <summary>
    /// Sets the entry at the <paramref name="index"/> of the tail to the <paramref name="encoded"/> value.
    /// </summary>
    /// <remarks>
    /// The end list of the <paramref name="count"/> of entries is at the <paramref name="ends"/>.
    /// </remarks>
    /// <exception cref="PacketException">The bytes would be too large.</exception>
    public static void SetEncodedEntry(
        ref byte[] bytes, int ends, int count, int index, ReadOnlySpan<byte> encoded)
    {
        Splice(ref bytes, ends, count, index, encoded);
    }

    /// <summary>
    /// Empties the entry at the <paramref name="index"/> of the tail, as an absent value is.
    /// </summary>
    /// <remarks>
    /// The end list of the <paramref name="count"/> of entries is at the <paramref name="ends"/>.
    /// </remarks>
    public static void ClearEntry(ref byte[] bytes, int ends, int count, int index)
    {
        Splice(ref bytes, ends, count, index, default);
    }

    /// <summary>
    /// Replaces the entry at the <paramref name="index"/> of the tail with the <paramref name="value"/>.
    /// </summary>
    /// <exception cref="PacketException">The bytes would be too large.</exception>
    private static void Splice(
        ref byte[] bytes, int ends, int count, int index, ReadOnlySpan<byte> value)
    {
        (int start, int end) = Ends.Range(bytes.AsSpan(ends), count, index);
        long delta = (long)value.Length - (end - start);
        if (delta == 0)
        {
            value.CopyTo(bytes.AsSpan(ends + start));
            return;
        }
        long length = bytes.Length + delta;
        if (length > Array.MaxLength || length - ends > uint.MaxValue)
        {
            throw new PacketException(PacketError.TooLarge);
        }
        byte[] result = new byte[length];
        bytes.AsSpan(0, ends + start).CopyTo(result);
        value.CopyTo(result.AsSpan(ends + start));
        bytes.AsSpan(ends + end).CopyTo(result.AsSpan(ends + start + value.Length));
        for (int moved = index; moved + 1 < count; moved++)
        {
            Span<byte> target = result.AsSpan(ends + Codec.EndSize * moved, Codec.EndSize);
            uint position = BinaryPrimitives.ReadUInt32LittleEndian(target);
            BinaryPrimitives.WriteUInt32LittleEndian(target, (uint)(position + delta));
        }
        bytes = result;
    }
}
