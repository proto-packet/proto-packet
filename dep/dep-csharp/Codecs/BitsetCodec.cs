using System;
using System.Text.Json;

namespace ProtoPacket.Codecs;

/// <summary>
/// The codec of a <c>bitset</c>, which is its bits and then a 1 bit, in the fewest bytes.
/// </summary>
/// <remarks>
/// <list type="bullet">
/// <item>A bitset without bits is no bytes.</item>
/// <item>In JSON, a value is a list of its bits as <c>bool</c> values.</item>
/// </list>
/// </remarks>
public readonly struct BitsetCodec : ICodec<Bitset>
{
    /// <inheritdoc/>
    public static int Size => Codec.VariableSize;

    /// <inheritdoc/>
    public static void Write(ref PacketWriter writer, Bitset value, int levels)
    {
        value.Encode(writer.Reserve(value.EncodedLength));
    }

    /// <inheritdoc/>
    public static Bitset Read(ReadOnlySpan<byte> source, int levels)
    {
        return Bitset.Decode(source);
    }

    /// <inheritdoc/>
    public static int Compare(Bitset x, Bitset y)
    {
        return x.CompareTo(y);
    }

    /// <inheritdoc/>
    public static bool AreEqual(Bitset x, Bitset y)
    {
        return x.Equals(y);
    }

    /// <inheritdoc/>
    public static int Hash(Bitset value)
    {
        return value.GetHashCode();
    }

    /// <inheritdoc/>
    public static void WriteJson(JsonWriter writer, Bitset value, int levels)
    {
        writer.StartArray();
        foreach (bool bit in value)
        {
            writer.Bool(bit);
        }
        writer.EndArray();
    }

    /// <inheritdoc/>
    public static Bitset ReadJson(ref Utf8JsonReader reader, int levels)
    {
        JsonRead.StartArray(ref reader);
        Bitset value = new Bitset();
        while (JsonRead.NextElement(ref reader))
        {
            value.Add(JsonRead.Bool(ref reader));
        }
        return value;
    }
}
