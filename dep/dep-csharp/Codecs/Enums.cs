using System;
using System.Buffers.Binary;
using System.Text.Json;

namespace ProtoPacket.Codecs;

/// <summary>
/// The parts of the codecs of enums that their cases don't change.
/// </summary>
/// <remarks>
/// <list type="bullet">
/// <item>An enum is the little-endian <c>u16</c> tag number of its case, which is never 0.</item>
/// <item>In JSON, a case is its name, and a case the type doesn't know is its tag number.</item>
/// </list>
/// </remarks>
public static class Enums
{
    /// <summary>
    /// The size of an enum.
    /// </summary>
    public const int Size = 2;

    /// <summary>
    /// Checks the <paramref name="tag"/> number of a value isn't 0.
    /// </summary>
    /// <exception cref="PacketException">The tag number is 0.</exception>
    public static ushort Tag(ushort tag)
    {
        if (tag == 0)
        {
            throw new PacketException(PacketError.InvalidEnum);
        }
        return tag;
    }

    /// <summary>
    /// Reads the tag number of the enum of the <paramref name="source"/>.
    /// </summary>
    /// <exception cref="PacketException">The bytes aren't 2, or the tag number is 0.</exception>
    public static ushort Read(ReadOnlySpan<byte> source)
    {
        Check.Exact(source, Size);
        return Tag(BinaryPrimitives.ReadUInt16LittleEndian(source));
    }

    /// <summary>
    /// Reads the tag number of a JSON number, from 1 to 65,535.
    /// </summary>
    /// <exception cref="PacketException">The token isn't the number of a tag.</exception>
    public static ushort ReadJson(ref Utf8JsonReader reader)
    {
        return (ushort)JsonRead.SmallInteger(ref reader, 1, ushort.MaxValue);
    }

    /// <summary>
    /// Reads the tag number of the text of a case that isn't one of the names of the type.
    /// </summary>
    /// <exception cref="PacketException">The text isn't a tag number.</exception>
    public static ushort ReadKey(ReadOnlySpan<byte> key)
    {
        ushort tag = JsonRead.Tag(key);
        if (tag == 0)
        {
            throw JsonRead.UnknownCase(key);
        }
        return tag;
    }
}
