using System;
using System.Buffers.Binary;
using System.Text.Json;

namespace ProtoPacket.Codecs;

/// <summary>
/// The codec of a <c>p32</c>, which is its little-endian bits.
/// </summary>
/// <remarks>
/// In JSON, a value is its number from 0 to 1, which is read as the nearest probability.
/// </remarks>
public readonly struct P32Codec : ICodec<Probability32>
{
    /// <inheritdoc/>
    public static int Size => 4;

    /// <inheritdoc/>
    public static bool IsPlain => BitConverter.IsLittleEndian;

    /// <inheritdoc/>
    public static void Write(ref PacketWriter writer, Probability32 value, int levels)
    {
        writer.WriteU32(value.Bits);
    }

    /// <inheritdoc/>
    public static Probability32 Read(ReadOnlySpan<byte> source, int levels)
    {
        Check.Exact(source, 4);
        return new Probability32(BinaryPrimitives.ReadUInt32LittleEndian(source));
    }

    /// <inheritdoc/>
    public static int Compare(Probability32 x, Probability32 y)
    {
        return x.CompareTo(y);
    }

    /// <inheritdoc/>
    public static bool AreEqual(Probability32 x, Probability32 y)
    {
        return x == y;
    }

    /// <inheritdoc/>
    public static int Hash(Probability32 value)
    {
        return value.GetHashCode();
    }

    /// <inheritdoc/>
    public static void WriteJson(JsonWriter writer, Probability32 value, int levels)
    {
        writer.F64(value.ToDouble());
    }

    /// <inheritdoc/>
    public static Probability32 ReadJson(ref Utf8JsonReader reader, int levels)
    {
        return Probability32.FromDouble(JsonRead.Probability(ref reader));
    }
}
