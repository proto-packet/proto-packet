using System;
using System.Collections.Generic;
using System.Numerics;

namespace ProtoPacket.Codecs;

/// <summary>
/// The writer of the fields of a message, which merges its unknown fields with its known ones.
/// </summary>
/// <remarks>
/// <list type="bullet">
/// <item>A message without fields is no bytes.</item>
/// <item>Any other message is a header and then its fields, ordered by tag number.</item>
/// <item>The header starts with the <c>u16</c> count of its tags above 64.</item>
/// <item>Then the <c>u64</c> bits of its tags 1 to 64, and its <c>u16</c> tags above 64.</item>
/// <item>Then an end for each field but the last.</item>
/// <item>An end counts from the start of the end list.</item>
/// </list>
/// </remarks>
public struct MessageWriter
{
    /// <summary>
    /// The most tag number of a tag bit.
    /// </summary>
    public const int BitTags = 64;

    /// <summary>
    /// The size of the header before the tags above 64.
    /// </summary>
    public const int HighTagsOffset = 10;

    private readonly UnknownFields? _unknownFields;
    private readonly int _count;
    private readonly int _ends;
    private int _index;
    private int _unknownIndex;

    /// <summary>
    /// Creates a new writer.
    /// </summary>
    private MessageWriter(UnknownFields? unknownFields, int count, int ends)
    {
        _unknownFields = unknownFields;
        _count = count;
        _ends = ends;
    }

    /// <summary>
    /// Writes the header of a message.
    /// </summary>
    /// <remarks>
    /// <list type="bullet">
    /// <item>The bits have bit <c>t - 1</c> set for each present tag <c>t</c> up to 64.</item>
    /// <item>The <paramref name="highTags"/> are the present known tags above 64, in order.</item>
    /// </list>
    /// </remarks>
    /// <exception cref="PacketException">An unknown field has the tag of a known field.</exception>
    public static MessageWriter Begin(
        ref PacketWriter writer,
        ulong bits,
        scoped ReadOnlySpan<ushort> highTags,
        UnknownFields? unknownFields)
    {
        int highCount = highTags.Length;
        if (unknownFields is not null)
        {
            foreach (KeyValuePair<ushort, byte[]> field in unknownFields)
            {
                if (field.Key <= BitTags)
                {
                    ulong bit = 1UL << (field.Key - 1);
                    if ((bits & bit) != 0)
                    {
                        throw Repeated(field.Key);
                    }
                    bits |= bit;
                }
                else
                {
                    if (highTags.Contains(field.Key))
                    {
                        throw Repeated(field.Key);
                    }
                    highCount++;
                }
            }
        }
        int count = BitOperations.PopCount(bits) + highCount;
        if (count == 0)
        {
            return default;
        }
        writer.WriteU16((ushort)highCount);
        writer.WriteU64(bits);
        WriteHighTags(ref writer, highTags, unknownFields);
        int ends = writer.Position;
        writer.WriteZeros(Ends.Size(count));
        return new MessageWriter(unknownFields, count, ends);
    }

    /// <summary>
    /// Starts the known field with the <paramref name="tag"/>, after the unknown fields before it.
    /// </summary>
    public void Field(ref PacketWriter writer, ushort tag)
    {
        WriteUnknownFields(ref writer, tag);
        Next(ref writer);
    }

    /// <summary>
    /// Ends the message, with the unknown fields after the known ones.
    /// </summary>
    public void End(ref PacketWriter writer)
    {
        WriteUnknownFields(ref writer, ushort.MaxValue + 1);
    }

    /// <summary>
    /// Writes the tags above 64, of the known and the unknown fields, in order.
    /// </summary>
    private static void WriteHighTags(
        ref PacketWriter writer, scoped ReadOnlySpan<ushort> highTags, UnknownFields? unknownFields)
    {
        int index = 0;
        if (unknownFields is not null)
        {
            foreach (KeyValuePair<ushort, byte[]> field in unknownFields)
            {
                if (field.Key <= BitTags)
                {
                    continue;
                }
                while (index < highTags.Length && highTags[index] < field.Key)
                {
                    writer.WriteU16(highTags[index++]);
                }
                writer.WriteU16(field.Key);
            }
        }
        while (index < highTags.Length)
        {
            writer.WriteU16(highTags[index++]);
        }
    }

    /// <summary>
    /// Writes the unknown fields with tags before the <paramref name="tag"/>.
    /// </summary>
    private void WriteUnknownFields(ref PacketWriter writer, int tag)
    {
        if (_unknownFields is null)
        {
            return;
        }
        while (_unknownIndex < _unknownFields.Count && _unknownFields[_unknownIndex].Key < tag)
        {
            Next(ref writer);
            writer.WriteBytes(_unknownFields[_unknownIndex++].Value);
        }
    }

    /// <summary>
    /// Ends the field before the next one.
    /// </summary>
    private void Next(ref PacketWriter writer)
    {
        if (_index > 0)
        {
            writer.SetEnd(_ends, _index - 1);
        }
        _index++;
    }

    /// <summary>
    /// Creates the exception of an unknown field with the tag of a known field.
    /// </summary>
    private static PacketException Repeated(ushort tag)
    {
        return new PacketException(
            PacketError.InvalidMessage, $"an unknown field has the tag {tag} of a known field");
    }
}
