using System;
using System.Text.Json;

namespace ProtoPacket.Codecs;

/// <summary>
/// The codec of an optional value of a value type, which is <c>null</c> when absent.
/// </summary>
/// <remarks>
/// <list type="bullet">
/// <item>The encoding is that of an optional value. (see <see cref="Optionals"/>)</item>
/// <item>An absent value is first.</item>
/// <item>In JSON, an absent value is <c>null</c>.</item>
/// </list>
/// </remarks>
public readonly struct ValueNullableCodec<T, TCodec> : ICodec<T?>
    where T : struct
    where TCodec : ICodec<T>
{
    /// <inheritdoc/>
    public static int Size => Optionals.Size<T, TCodec>();

    /// <inheritdoc/>
    public static void Write(ref PacketWriter writer, T? value, int levels)
    {
        Optionals.Write<T, TCodec>(ref writer, value.HasValue, value.GetValueOrDefault(), levels);
    }

    /// <inheritdoc/>
    public static T? Read(ReadOnlySpan<byte> source, int levels)
    {
        return Optionals.Read<T, TCodec>(source, levels, out T value) ? value : null;
    }

    /// <inheritdoc/>
    public static int Compare(T? x, T? y)
    {
        return Optionals.Compare<T, TCodec>(
            x.HasValue, x.GetValueOrDefault(), y.HasValue, y.GetValueOrDefault());
    }

    /// <inheritdoc/>
    public static bool AreEqual(T? x, T? y)
    {
        return x.HasValue == y.HasValue
            && (!x.HasValue || TCodec.AreEqual(x.GetValueOrDefault(), y.GetValueOrDefault()));
    }

    /// <inheritdoc/>
    public static int Hash(T? value)
    {
        return value.HasValue ? TCodec.Hash(value.GetValueOrDefault()) : 0;
    }

    /// <inheritdoc/>
    public static void WriteJson(JsonWriter writer, T? value, int levels)
    {
        if (value.HasValue)
        {
            TCodec.WriteJson(writer, value.GetValueOrDefault(), levels);
        }
        else
        {
            writer.Null();
        }
    }

    /// <inheritdoc/>
    public static T? ReadJson(ref Utf8JsonReader reader, int levels)
    {
        return reader.TokenType == JsonTokenType.Null ? null : TCodec.ReadJson(ref reader, levels);
    }

    /// <summary>
    /// Writes the optional <paramref name="value"/> of a field, whose presence is apart.
    /// </summary>
    public static void WriteField(ref PacketWriter writer, T? value, int levels)
    {
        Optionals.WriteField<T, TCodec>(
            ref writer, value.HasValue, value.GetValueOrDefault(), levels);
    }

    /// <summary>
    /// Reads the optional value of a field, which is present if <paramref name="isPresent"/>.
    /// </summary>
    public static T? ReadField(ReadOnlySpan<byte> source, bool isPresent, int levels)
    {
        return Optionals.ReadField<T, TCodec>(source, isPresent, levels, out T value)
            ? value
            : null;
    }
}
