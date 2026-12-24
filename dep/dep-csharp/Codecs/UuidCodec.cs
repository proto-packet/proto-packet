using System;
using System.Buffers;
using System.Text;
using System.Text.Json;

namespace ProtoPacket.Codecs;

/// <summary>
/// The codec of a <c>uuid</c>, which is its 16 bytes in the order of RFC 9562.
/// </summary>
/// <remarks>
/// <list type="bullet">
/// <item>The values are ordered by their bytes.</item>
/// <item>In JSON, a value is its lowercase hyphenated text.</item>
/// <item>A reader also takes the text without hyphens, in braces, or after <c>urn:uuid:</c>.</item>
/// <item>A reader takes the hex digits in either case.</item>
/// </list>
/// </remarks>
public readonly struct UuidCodec : ICodec<Guid>
{
    /// <summary>
    /// The characters of the text of a uuid.
    /// </summary>
    private static readonly SearchValues<char> Characters =
        SearchValues.Create("-0123456789ABCDEFabcdef{}");

    /// <inheritdoc/>
    public static int Size => 16;

    /// <inheritdoc/>
    public static bool IsTextKey => true;

    /// <inheritdoc/>
    public static void Write(ref PacketWriter writer, Guid value, int levels)
    {
        value.TryWriteBytes(writer.Reserve(16), bigEndian: true, out _);
    }

    /// <inheritdoc/>
    public static Guid Read(ReadOnlySpan<byte> source, int levels)
    {
        Check.Exact(source, 16);
        return new Guid(source, bigEndian: true);
    }

    /// <inheritdoc/>
    public static int Compare(Guid x, Guid y)
    {
        Span<byte> left = stackalloc byte[16];
        Span<byte> right = stackalloc byte[16];
        x.TryWriteBytes(left, bigEndian: true, out _);
        y.TryWriteBytes(right, bigEndian: true, out _);
        return left.SequenceCompareTo(right);
    }

    /// <inheritdoc/>
    public static bool AreEqual(Guid x, Guid y)
    {
        return x == y;
    }

    /// <inheritdoc/>
    public static int Hash(Guid value)
    {
        return value.GetHashCode();
    }

    /// <inheritdoc/>
    public static void WriteJson(JsonWriter writer, Guid value, int levels)
    {
        writer.Text(value.ToString("D"));
    }

    /// <inheritdoc/>
    public static Guid ReadJson(ref Utf8JsonReader reader, int levels)
    {
        if (reader.TokenType != JsonTokenType.String)
        {
            throw JsonRead.Unexpected(ref reader, "a uuid");
        }
        return ReadKey(JsonRead.Utf8(ref reader));
    }

    /// <inheritdoc/>
    public static void WriteKey(JsonWriter writer, Guid value)
    {
        writer.NameText(value.ToString("D"));
    }

    /// <inheritdoc/>
    public static Guid ReadKey(ReadOnlySpan<byte> key)
    {
        string text = Encoding.UTF8.GetString(key);
        string format = text.Length switch
        {
            32 => "N",
            38 => "B",
            _ => "D",
        };
        if (text.StartsWith("urn:uuid:", StringComparison.OrdinalIgnoreCase))
        {
            text = text["urn:uuid:".Length..];
        }
        // `TryParseExact` also takes white space, a `+` and a `0x`.
        if (text.AsSpan().IndexOfAnyExcept(Characters) >= 0
            || !Guid.TryParseExact(text, format, out Guid value))
        {
            throw PacketException.Json("expected the text of a uuid");
        }
        return value;
    }
}
