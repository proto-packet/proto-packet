using System;
using System.Buffers;
using System.Buffers.Binary;
using System.Text;
using System.Text.Json;

namespace ProtoPacket.Codecs;

/// <summary>
/// The codec of a <c>char</c>, which is the little-endian <c>u32</c> of a Unicode scalar value.
/// </summary>
/// <remarks>
/// In JSON, a value is a string of the one character.
/// </remarks>
public readonly struct CharCodec : ICodec<Rune>
{
    /// <inheritdoc/>
    public static int Size => 4;

    /// <inheritdoc/>
    public static bool IsTextKey => true;

    /// <inheritdoc/>
    public static void Write(ref PacketWriter writer, Rune value, int levels)
    {
        writer.WriteU32((uint)value.Value);
    }

    /// <inheritdoc/>
    public static Rune Read(ReadOnlySpan<byte> source, int levels)
    {
        Check.Exact(source, 4);
        uint value = BinaryPrimitives.ReadUInt32LittleEndian(source);
        if (!Rune.IsValid(value))
        {
            throw new PacketException(PacketError.InvalidChar);
        }
        return new Rune(value);
    }

    /// <inheritdoc/>
    public static int Compare(Rune x, Rune y)
    {
        return x.Value.CompareTo(y.Value);
    }

    /// <inheritdoc/>
    public static bool AreEqual(Rune x, Rune y)
    {
        return x == y;
    }

    /// <inheritdoc/>
    public static int Hash(Rune value)
    {
        return value.GetHashCode();
    }

    /// <inheritdoc/>
    public static void WriteJson(JsonWriter writer, Rune value, int levels)
    {
        writer.Text(value.ToString());
    }

    /// <inheritdoc/>
    public static Rune ReadJson(ref Utf8JsonReader reader, int levels)
    {
        if (reader.TokenType != JsonTokenType.String)
        {
            throw JsonRead.Unexpected(ref reader, "a char");
        }
        return ReadKey(JsonRead.Utf8(ref reader));
    }

    /// <inheritdoc/>
    public static void WriteKey(JsonWriter writer, Rune value)
    {
        writer.NameText(value.ToString());
    }

    /// <inheritdoc/>
    public static Rune ReadKey(ReadOnlySpan<byte> key)
    {
        OperationStatus status = Rune.DecodeFromUtf8(key, out Rune value, out int length);
        if (status != OperationStatus.Done || length != key.Length)
        {
            throw PacketException.Json("expected a string of one char");
        }
        return value;
    }
}
