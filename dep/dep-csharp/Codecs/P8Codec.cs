using System;
using System.Text.Json;

namespace ProtoPacket.Codecs;

/// <summary>
/// The codec of a <c>p8</c>, which is its bits.
/// </summary>
/// <remarks>
/// In JSON, a value is its number from 0 to 1, which is read as the nearest probability.
/// </remarks>
public readonly struct P8Codec : ICodec<Probability8>
{
    /// <inheritdoc/>
    public static int Size => 1;

    /// <inheritdoc/>
    public static bool IsPlain => true;

    /// <inheritdoc/>
    public static void Write(ref PacketWriter writer, Probability8 value, int levels)
    {
        writer.WriteByte(value.Bits);
    }

    /// <inheritdoc/>
    public static Probability8 Read(ReadOnlySpan<byte> source, int levels)
    {
        Check.Exact(source, 1);
        return new Probability8(source[0]);
    }

    /// <inheritdoc/>
    public static int Compare(Probability8 x, Probability8 y)
    {
        return x.CompareTo(y);
    }

    /// <inheritdoc/>
    public static bool AreEqual(Probability8 x, Probability8 y)
    {
        return x == y;
    }

    /// <inheritdoc/>
    public static int Hash(Probability8 value)
    {
        return value.GetHashCode();
    }

    /// <inheritdoc/>
    public static void WriteJson(JsonWriter writer, Probability8 value, int levels)
    {
        writer.F64(value.ToDouble());
    }

    /// <inheritdoc/>
    public static Probability8 ReadJson(ref Utf8JsonReader reader, int levels)
    {
        return Probability8.FromDouble(JsonRead.Probability(ref reader));
    }
}
