using System;
using System.Buffers.Binary;

namespace ProtoPacket.Codecs;

/// <summary>
/// The parts of the codecs of variants that their cases don't change.
/// </summary>
/// <remarks>
/// A variant is the <c>u16</c> tag number of its case and then the value of the case.
/// </remarks>
public static class Variants
{
    /// <summary>
    /// The size of the tag number.
    /// </summary>
    public const int TagSize = 2;

    /// <summary>
    /// Reads the tag number of the variant of the <paramref name="source"/>.
    /// </summary>
    /// <exception cref="PacketException">The bytes have no tag number, or it is 0.</exception>
    public static ushort Tag(ReadOnlySpan<byte> source)
    {
        Check.AtLeast(source, TagSize);
        ushort tag = BinaryPrimitives.ReadUInt16LittleEndian(source);
        if (tag == 0)
        {
            throw new PacketException(PacketError.InvalidVariant);
        }
        return tag;
    }

    /// <summary>
    /// Sets the encoded <paramref name="variant"/> to the case with the <paramref name="tag"/> and the <paramref name="value"/>.
    /// </summary>
    /// <remarks>
    /// The value is written like a case of a variant at the top, one level below it.
    /// </remarks>
    /// <exception cref="PacketException">The value can't be encoded.</exception>
    public static void SetCase<T, TCodec>(ref byte[] variant, ushort tag, T value)
        where TCodec : IEncoder<T>
    {
        PacketWriter writer = new PacketWriter(PacketWriter.DefaultCapacity);
        try
        {
            writer.WriteU16(tag);
            TCodec.Write(ref writer, value, Codec.Below(Codec.MaxLevels));
            variant = writer.Written.ToArray();
        }
        finally
        {
            writer.Dispose();
        }
    }

    /// <summary>
    /// Sets the encoded <paramref name="variant"/> to the case with the <paramref name="tag"/>, which has no value.
    /// </summary>
    public static void SetEmptyCase(ref byte[] variant, ushort tag)
    {
        variant = new byte[TagSize];
        BinaryPrimitives.WriteUInt16LittleEndian(variant, tag);
    }

    /// <summary>
    /// Checks the <paramref name="tagNumber"/> of an unknown case isn't 0 or one of the <paramref name="known"/> tag numbers.
    /// </summary>
    /// <exception cref="ArgumentException">The tag number is 0, or is known.</exception>
    public static void CheckUnrecognized(ushort tagNumber, params ReadOnlySpan<ushort> known)
    {
        if (tagNumber == 0)
        {
            throw new ArgumentException("a tag number is never 0", nameof(tagNumber));
        }
        if (known.Contains(tagNumber))
        {
            throw new ArgumentException(
                $"the tag number {tagNumber} is of a known case", nameof(tagNumber));
        }
    }

    /// <summary>
    /// Writes the tag number and the encoded <paramref name="value"/> of an unknown case.
    /// </summary>
    public static void WriteUnrecognized(
        ref PacketWriter writer, ushort tag, ReadOnlySpan<byte> value)
    {
        writer.WriteU16(tag);
        writer.WriteBytes(value);
    }

    /// <summary>
    /// Checks if the cases that the type doesn't know are equal.
    /// </summary>
    public static bool AreEqual(
        ushort xTag, ReadOnlySpan<byte> x, ushort yTag, ReadOnlySpan<byte> y)
    {
        return xTag == yTag && x.SequenceEqual(y);
    }

    /// <summary>
    /// Gets the hash code of a case that the type doesn't know.
    /// </summary>
    public static int Hash(ushort tag, ReadOnlySpan<byte> value)
    {
        HashCode hash = default;
        hash.Add(tag);
        hash.AddBytes(value);
        return hash.ToHashCode();
    }

    /// <summary>
    /// Writes the JSON object of an unknown case, of its tag number and its base-64 bytes.
    /// </summary>
    public static void WriteJson(JsonWriter writer, ushort tag, ReadOnlySpan<byte> value)
    {
        writer.StartObject();
        writer.NameNumber(tag);
        writer.Base64(value);
        writer.EndObject();
    }

    /// <summary>
    /// Writes the JSON object of a case, with its <paramref name="name"/> and then its value.
    /// </summary>
    public static void StartJson(JsonWriter writer, ReadOnlySpan<byte> name)
    {
        writer.StartObject();
        writer.Name(name);
    }
}
