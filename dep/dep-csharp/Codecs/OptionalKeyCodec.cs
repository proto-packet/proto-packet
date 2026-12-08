using System;
using System.Text.Json;

namespace ProtoPacket.Codecs;

/// <summary>
/// The codec of an optional key of a map, of the <typeparamref name="TCodec"/>.
/// </summary>
/// <remarks>
/// <list type="bullet">
/// <item>A key is never <c>null</c>, so an optional key is an <see cref="Option{T}"/>.</item>
/// <item>The encoding is that of an optional value. (see <see cref="Optionals"/>)</item>
/// <item>In JSON, an absent key is <c>null</c>.</item>
/// </list>
/// </remarks>
public readonly struct OptionalKeyCodec<T, TCodec> : ICodec<Option<T>>
    where TCodec : ICodec<T>
{
    /// <inheritdoc/>
    public static int Size => OptionCodec<T, TCodec>.Size;

    /// <inheritdoc/>
    public static void Write(ref PacketWriter writer, Option<T> value, int levels)
    {
        OptionCodec<T, TCodec>.Write(ref writer, value, levels);
    }

    /// <inheritdoc/>
    public static Option<T> Read(ReadOnlySpan<byte> source, int levels)
    {
        return OptionCodec<T, TCodec>.Read(source, levels);
    }

    /// <inheritdoc/>
    public static int Compare(Option<T> x, Option<T> y)
    {
        return OptionCodec<T, TCodec>.Compare(x, y);
    }

    /// <inheritdoc/>
    public static bool AreEqual(Option<T> x, Option<T> y)
    {
        return OptionCodec<T, TCodec>.AreEqual(x, y);
    }

    /// <inheritdoc/>
    public static int Hash(Option<T> value)
    {
        return OptionCodec<T, TCodec>.Hash(value);
    }

    /// <inheritdoc/>
    public static void WriteJson(JsonWriter writer, Option<T> value, int levels)
    {
        if (value.HasValue)
        {
            TCodec.WriteJson(writer, value.Value, levels);
        }
        else
        {
            writer.Null();
        }
    }

    /// <inheritdoc/>
    public static Option<T> ReadJson(ref Utf8JsonReader reader, int levels)
    {
        return reader.TokenType == JsonTokenType.Null
            ? default
            : new Option<T>(TCodec.ReadJson(ref reader, levels));
    }
}
