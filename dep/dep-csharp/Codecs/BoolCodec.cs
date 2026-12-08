using System;
using System.Text.Json;

namespace ProtoPacket.Codecs;

/// <summary>
/// The codec of a <c>bool</c>: a byte of 0 or 1, or a bit in a struct, an array, a list or a map.
/// </summary>
public readonly struct BoolCodec : ICodec<bool>
{
    /// <inheritdoc/>
    public static int Size => 1;

    /// <inheritdoc/>
    public static bool IsBit => true;

    /// <inheritdoc/>
    public static void Write(ref PacketWriter writer, bool value, int levels)
    {
        writer.WriteByte(value ? (byte)1 : (byte)0);
    }

    /// <inheritdoc/>
    public static bool Read(ReadOnlySpan<byte> source, int levels)
    {
        Check.Exact(source, 1);
        return source[0] switch
        {
            0 => false,
            1 => true,
            _ => throw new PacketException(PacketError.InvalidBool),
        };
    }

    /// <inheritdoc/>
    public static int Compare(bool x, bool y)
    {
        return x.CompareTo(y);
    }

    /// <inheritdoc/>
    public static bool AreEqual(bool x, bool y)
    {
        return x == y;
    }

    /// <inheritdoc/>
    public static int Hash(bool value)
    {
        return value.GetHashCode();
    }

    /// <inheritdoc/>
    public static void WriteJson(JsonWriter writer, bool value, int levels)
    {
        writer.Bool(value);
    }

    /// <inheritdoc/>
    public static bool ReadJson(ref Utf8JsonReader reader, int levels)
    {
        return JsonRead.Bool(ref reader);
    }

    /// <inheritdoc/>
    public static bool ToBit(bool value)
    {
        return value;
    }

    /// <inheritdoc/>
    public static bool FromBit(bool bit)
    {
        return bit;
    }
}
