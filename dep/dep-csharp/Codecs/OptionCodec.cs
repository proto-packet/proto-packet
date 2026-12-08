using System;
using System.Text.Json;

namespace ProtoPacket.Codecs;

/// <summary>
/// The codec of an optional value of a type that is optional itself.
/// </summary>
/// <remarks>
/// <list type="bullet">
/// <item>The encoding is that of an optional value. (see <see cref="Optionals"/>)</item>
/// <item>An absent value is first.</item>
/// <item>In JSON, a value is a list of no values when absent, or of the value when present.</item>
/// </list>
/// </remarks>
public readonly struct OptionCodec<T, TCodec> : ICodec<Option<T>>
    where TCodec : ICodec<T>
{
    /// <inheritdoc/>
    public static int Size => Optionals.Size<T, TCodec>();

    /// <inheritdoc/>
    public static void Write(ref PacketWriter writer, Option<T> value, int levels)
    {
        value.TryGetValue(out T? present);
        Optionals.Write<T, TCodec>(ref writer, value.HasValue, present!, levels);
    }

    /// <inheritdoc/>
    public static Option<T> Read(ReadOnlySpan<byte> source, int levels)
    {
        return Optionals.Read<T, TCodec>(source, levels, out T value)
            ? new Option<T>(value)
            : default;
    }

    /// <inheritdoc/>
    public static int Compare(Option<T> x, Option<T> y)
    {
        x.TryGetValue(out T? left);
        y.TryGetValue(out T? right);
        return Optionals.Compare<T, TCodec>(x.HasValue, left!, y.HasValue, right!);
    }

    /// <inheritdoc/>
    public static bool AreEqual(Option<T> x, Option<T> y)
    {
        return x.HasValue == y.HasValue && (!x.HasValue || TCodec.AreEqual(x.Value, y.Value));
    }

    /// <inheritdoc/>
    public static int Hash(Option<T> value)
    {
        return value.HasValue ? HashCode.Combine(true, TCodec.Hash(value.Value)) : 0;
    }

    /// <inheritdoc/>
    public static void WriteJson(JsonWriter writer, Option<T> value, int levels)
    {
        writer.StartArray();
        if (value.HasValue)
        {
            TCodec.WriteJson(writer, value.Value, levels);
        }
        writer.EndArray();
    }

    /// <inheritdoc/>
    public static Option<T> ReadJson(ref Utf8JsonReader reader, int levels)
    {
        JsonRead.StartArray(ref reader);
        if (!JsonRead.NextElement(ref reader))
        {
            return default;
        }
        Option<T> value = new Option<T>(TCodec.ReadJson(ref reader, levels));
        if (JsonRead.NextElement(ref reader))
        {
            throw PacketException.Json("expected a list of zero or one values");
        }
        return value;
    }

    /// <summary>
    /// Writes the optional <paramref name="value"/> of a field, whose presence is apart.
    /// </summary>
    public static void WriteField(ref PacketWriter writer, Option<T> value, int levels)
    {
        value.TryGetValue(out T? present);
        Optionals.WriteField<T, TCodec>(ref writer, value.HasValue, present!, levels);
    }

    /// <summary>
    /// Reads the optional value of a field, which is present if <paramref name="isPresent"/>.
    /// </summary>
    public static Option<T> ReadField(ReadOnlySpan<byte> source, bool isPresent, int levels)
    {
        return Optionals.ReadField<T, TCodec>(source, isPresent, levels, out T value)
            ? new Option<T>(value)
            : default;
    }
}
