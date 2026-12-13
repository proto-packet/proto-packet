using System;
using System.Buffers.Binary;
using System.Text.Json;

namespace ProtoPacket.Codecs;

/// <summary>
/// The codec of a <c>p16</c>, which is its little-endian bits.
/// </summary>
/// <remarks>
/// In JSON, a value is its number from 0 to 1, which is read as the nearest probability.
/// </remarks>
public readonly struct P16Codec : ICodec<Probability16>
{
    /// <inheritdoc/>
    public static int Size => 2;

    /// <inheritdoc/>
    public static bool IsPlain => BitConverter.IsLittleEndian;

    /// <inheritdoc/>
    public static void Write(ref PacketWriter writer, Probability16 value, int levels)
    {
        writer.WriteU16(value.Bits);
    }

    /// <inheritdoc/>
    public static Probability16 Read(ReadOnlySpan<byte> source, int levels)
    {
        Check.Exact(source, 2);
        return new Probability16(BinaryPrimitives.ReadUInt16LittleEndian(source));
    }

    /// <inheritdoc/>
    public static int Compare(Probability16 x, Probability16 y)
    {
        return x.CompareTo(y);
    }

    /// <inheritdoc/>
    public static bool AreEqual(Probability16 x, Probability16 y)
    {
        return x == y;
    }

    /// <inheritdoc/>
    public static int Hash(Probability16 value)
    {
        return value.GetHashCode();
    }

    /// <inheritdoc/>
    public static void WriteJson(JsonWriter writer, Probability16 value, int levels)
    {
        writer.F64(value.ToDouble());
    }

    /// <inheritdoc/>
    public static Probability16 ReadJson(ref Utf8JsonReader reader, int levels)
    {
        return Probability16.FromDouble(JsonRead.Probability(ref reader));
    }
}
