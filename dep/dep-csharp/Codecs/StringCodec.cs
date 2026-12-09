using System;
using System.Text;
using System.Text.Json;

namespace ProtoPacket.Codecs;

/// <summary>
/// The codec of a <c>string</c>, which is its UTF-8 bytes.
/// </summary>
/// <remarks>
/// <list type="bullet">
/// <item>A string with a surrogate that isn't in a pair can't be encoded.</item>
/// <item>The values are ordered by their UTF-8 bytes, the order of their code points.</item>
/// </list>
/// </remarks>
public readonly struct StringCodec : IRefCodec<string, string>
{
    /// <inheritdoc/>
    public static int Size => Codec.VariableSize;

    /// <inheritdoc/>
    public static bool IsTextKey => true;

    /// <inheritdoc/>
    public static void Write(ref PacketWriter writer, string value, int levels)
    {
        writer.WriteUtf8(value);
    }

    /// <inheritdoc/>
    public static string Read(ReadOnlySpan<byte> source, int levels)
    {
        if (!System.Text.Unicode.Utf8.IsValid(source))
        {
            throw new PacketException(PacketError.InvalidUtf8);
        }
        return Encoding.UTF8.GetString(source);
    }

    /// <inheritdoc/>
    public static void Validate(ReadOnlySpan<byte> source, int levels)
    {
        if (!System.Text.Unicode.Utf8.IsValid(source))
        {
            throw new PacketException(PacketError.InvalidUtf8);
        }
    }

    /// <inheritdoc/>
    /// <remarks>
    /// A string is decoded each time it is read.
    /// </remarks>
    public static string ReadRef(ReadOnlyMemory<byte> source)
    {
        return Encoding.UTF8.GetString(source.Span);
    }

    /// <inheritdoc/>
    /// <remarks>
    /// The first different UTF-16 units are compared as code points, a surrogate above the others.
    /// </remarks>
    public static int Compare(string x, string y)
    {
        int common = x.AsSpan().CommonPrefixLength(y);
        if (common == x.Length || common == y.Length)
        {
            return x.Length.CompareTo(y.Length);
        }
        return Order(x[common]).CompareTo(Order(y[common]));
    }

    /// <inheritdoc/>
    public static bool AreEqual(string x, string y)
    {
        return string.Equals(x, y, StringComparison.Ordinal);
    }

    /// <inheritdoc/>
    public static int Hash(string value)
    {
        return StringComparer.Ordinal.GetHashCode(value);
    }

    /// <inheritdoc/>
    public static void WriteJson(JsonWriter writer, string value, int levels)
    {
        writer.Text(value);
    }

    /// <inheritdoc/>
    public static string ReadJson(ref Utf8JsonReader reader, int levels)
    {
        if (reader.TokenType != JsonTokenType.String)
        {
            throw JsonRead.Unexpected(ref reader, "a string");
        }
        return JsonRead.Text(ref reader);
    }

    /// <inheritdoc/>
    public static void WriteKey(JsonWriter writer, string value)
    {
        writer.NameText(value);
    }

    /// <inheritdoc/>
    public static string ReadKey(ReadOnlySpan<byte> key)
    {
        return Encoding.UTF8.GetString(key);
    }

    /// <summary>
    /// Gets the place of the UTF-16 <paramref name="unit"/> in the order of code points.
    /// </summary>
    /// <remarks>
    /// A surrogate is part of a code point above <c>0xFFFF</c>, so it goes after every other unit.
    /// </remarks>
    private static int Order(char unit)
    {
        return unit >= 0xE000 ? unit - 0x800 : char.IsSurrogate(unit) ? unit + 0x2000 : unit;
    }
}
