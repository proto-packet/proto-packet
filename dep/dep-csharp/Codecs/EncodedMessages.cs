using System;
using System.Buffers.Binary;
using System.Collections.Generic;
using System.Numerics;

namespace ProtoPacket.Codecs;

/// <summary>
/// The fields of a valid encoded message, found by tag number without reading the others.
/// </summary>
/// <remarks>
/// <list type="bullet">
/// <item>A tag up to 64 is found from the bits of the header, and any other by a binary search.</item>
/// <item>A field that is set is written in place when its size doesn't change, or else the message is rewritten.</item>
/// <item>A value is written like a field of a message at the top, one level below it.</item>
/// </list>
/// </remarks>
public static class EncodedMessages
{
    /// <summary>
    /// Gets the value of the field with the <paramref name="tag"/>. Returns <c>false</c> if it is absent.
    /// </summary>
    public static bool TryGet(ReadOnlyMemory<byte> message, ushort tag, out ReadOnlyMemory<byte> value)
    {
        value = default;
        if (!TryFind(message.Span, tag, out int start, out int end))
        {
            return false;
        }
        value = message[start..end];
        return true;
    }

    /// <summary>
    /// Sets the field with the <paramref name="tag"/> to the <paramref name="value"/>.
    /// </summary>
    /// <exception cref="PacketException">The value can't be encoded.</exception>
    public static void Set<T, TCodec>(ref byte[] message, ushort tag, T value)
        where TCodec : IEncoder<T>
    {
        PacketWriter writer = new PacketWriter(PacketWriter.DefaultCapacity);
        try
        {
            TCodec.Write(ref writer, value, Codec.Below(Codec.MaxLevels));
            Replace(ref message, tag, writer.Written, true);
        }
        finally
        {
            writer.Dispose();
        }
    }

    /// <summary>
    /// Sets the field with the <paramref name="tag"/> to the <paramref name="encoded"/> value.
    /// </summary>
    /// <exception cref="PacketException">The message would be too large.</exception>
    public static void SetEncoded(ref byte[] message, ushort tag, ReadOnlySpan<byte> encoded)
    {
        Replace(ref message, tag, encoded, true);
    }

    /// <summary>
    /// Removes the field with the <paramref name="tag"/>. Returns <c>false</c> if it is absent.
    /// </summary>
    public static bool Clear(ref byte[] message, ushort tag)
    {
        if (!TryFind(message, tag, out _, out _))
        {
            return false;
        }
        Replace(ref message, tag, default, false);
        return true;
    }

    /// <summary>
    /// Removes the fields whose tags aren't in the <paramref name="knownTags"/>.
    /// </summary>
    /// <remarks>
    /// The known tags are in increasing order.
    /// </remarks>
    public static void ClearUnknown(ref byte[] message, ushort[] knownTags)
    {
        List<(ushort Tag, int Start, int End)> fields = Fields(message);
        if (fields.RemoveAll(field => Array.BinarySearch(knownTags, field.Tag) < 0) > 0)
        {
            message = Write(message, fields, -1, default);
        }
    }

    /// <summary>
    /// Gets the tag and the value of each field, in the order of the tags.
    /// </summary>
    internal static List<KeyValuePair<ushort, ReadOnlyMemory<byte>>> All(ReadOnlyMemory<byte> message)
    {
        List<KeyValuePair<ushort, ReadOnlyMemory<byte>>> fields = [];
        foreach ((ushort tag, int start, int end) in Fields(message.Span))
        {
            fields.Add(new KeyValuePair<ushort, ReadOnlyMemory<byte>>(tag, message[start..end]));
        }
        return fields;
    }

    /// <summary>
    /// Finds the start and the end of the field with the <paramref name="tag"/>. Returns <c>false</c> if it is absent.
    /// </summary>
    private static bool TryFind(ReadOnlySpan<byte> message, ushort tag, out int start, out int end)
    {
        start = 0;
        end = 0;
        if (message.IsEmpty || tag == 0)
        {
            return false;
        }
        int high = BinaryPrimitives.ReadUInt16LittleEndian(message);
        ulong bits = BinaryPrimitives.ReadUInt64LittleEndian(message[2..]);
        int low = BitOperations.PopCount(bits);
        int index;
        if (tag <= MessageWriter.BitTags)
        {
            ulong bit = 1UL << (tag - 1);
            if ((bits & bit) == 0)
            {
                return false;
            }
            index = BitOperations.PopCount(bits & (bit - 1));
        }
        else
        {
            int found = FindHighTag(message, high, tag);
            if (found < 0)
            {
                return false;
            }
            index = low + found;
        }
        int ends = MessageWriter.HighTagsOffset + 2 * high;
        (start, end) = Ends.Range(message[ends..], low + high, index);
        start += ends;
        end += ends;
        return true;
    }

    /// <summary>
    /// Gets the index of the <paramref name="tag"/> in the tags above 64, or -1.
    /// </summary>
    private static int FindHighTag(ReadOnlySpan<byte> message, int high, ushort tag)
    {
        int low = 0;
        int top = high - 1;
        while (low <= top)
        {
            int middle = low + ((top - low) >> 1);
            int offset = MessageWriter.HighTagsOffset + 2 * middle;
            ushort found = BinaryPrimitives.ReadUInt16LittleEndian(message[offset..]);
            if (found == tag)
            {
                return middle;
            }
            if (found < tag)
            {
                low = middle + 1;
            }
            else
            {
                top = middle - 1;
            }
        }
        return -1;
    }

    /// <summary>
    /// Gets the tag, the start and the end of each field, in the order of the tags.
    /// </summary>
    private static List<(ushort Tag, int Start, int End)> Fields(ReadOnlySpan<byte> message)
    {
        List<(ushort Tag, int Start, int End)> fields = [];
        if (message.IsEmpty)
        {
            return fields;
        }
        int high = BinaryPrimitives.ReadUInt16LittleEndian(message);
        ulong bits = BinaryPrimitives.ReadUInt64LittleEndian(message[2..]);
        int count = BitOperations.PopCount(bits) + high;
        int ends = MessageWriter.HighTagsOffset + 2 * high;
        ReadOnlySpan<byte> values = message[ends..];
        for (int index = 0; index < count; index++)
        {
            ushort tag;
            if (bits != 0)
            {
                tag = (ushort)(BitOperations.TrailingZeroCount(bits) + 1);
                bits &= bits - 1;
            }
            else
            {
                int offset = MessageWriter.HighTagsOffset + 2 * (index - (count - high));
                tag = BinaryPrimitives.ReadUInt16LittleEndian(message[offset..]);
            }
            (int start, int end) = Ends.Range(values, count, index);
            fields.Add((tag, ends + start, ends + end));
        }
        return fields;
    }

    /// <summary>
    /// Replaces the field with the <paramref name="tag"/> with the <paramref name="value"/>, or removes it.
    /// </summary>
    /// <exception cref="PacketException">The message would be too large.</exception>
    private static void Replace(
        ref byte[] message, ushort tag, ReadOnlySpan<byte> value, bool isPresent)
    {
        if (isPresent && TryFind(message, tag, out int start, out int end) && end - start == value.Length)
        {
            value.CopyTo(message.AsSpan(start));
            return;
        }
        List<(ushort Tag, int Start, int End)> fields = Fields(message);
        fields.RemoveAll(field => field.Tag == tag);
        int inserted = -1;
        if (isPresent)
        {
            inserted = fields.FindIndex(field => field.Tag > tag);
            inserted = inserted < 0 ? fields.Count : inserted;
            fields.Insert(inserted, (tag, 0, 0));
        }
        message = Write(message, fields, inserted, value);
    }

    /// <summary>
    /// Writes the <paramref name="fields"/> of the <paramref name="message"/>, with the <paramref name="value"/> for the one at the <paramref name="inserted"/> index.
    /// </summary>
    /// <remarks>
    /// An index of -1 is none of the fields.
    /// </remarks>
    /// <exception cref="PacketException">The message would be too large.</exception>
    private static byte[] Write(
        ReadOnlySpan<byte> message,
        List<(ushort Tag, int Start, int End)> fields,
        int inserted,
        ReadOnlySpan<byte> value)
    {
        if (fields.Count == 0)
        {
            return [];
        }
        PacketWriter writer = new PacketWriter(message.Length + value.Length + MessageWriter.HighTagsOffset);
        try
        {
            ulong bits = 0;
            int high = 0;
            foreach ((ushort fieldTag, _, _) in fields)
            {
                if (fieldTag <= MessageWriter.BitTags)
                {
                    bits |= 1UL << (fieldTag - 1);
                }
                else
                {
                    high++;
                }
            }
            writer.WriteU16((ushort)high);
            writer.WriteU64(bits);
            foreach ((ushort fieldTag, _, _) in fields)
            {
                if (fieldTag > MessageWriter.BitTags)
                {
                    writer.WriteU16(fieldTag);
                }
            }
            int ends = writer.Position;
            writer.WriteZeros(Ends.Size(fields.Count));
            for (int index = 0; index < fields.Count; index++)
            {
                (_, int fieldStart, int fieldEnd) = fields[index];
                writer.WriteBytes(index == inserted ? value : message[fieldStart..fieldEnd]);
                if (index + 1 < fields.Count)
                {
                    writer.SetEnd(ends, index);
                }
            }
            return writer.Written.ToArray();
        }
        finally
        {
            writer.Dispose();
        }
    }
}
