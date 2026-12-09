using System;
using System.Buffers;
using System.Text;
using System.Text.Json;
using ProtoPacket.Codecs;

namespace ProtoPacket;

/// <summary>
/// The encoding, decoding and JSON text of the values of the types of a codec.
/// </summary>
/// <remarks>
/// A value nests at most <see cref="Codec.MaxLevels"/> structs, messages and variants, with itself.
/// </remarks>
public static class Packet
{
    /// <summary>
    /// The strict UTF-8 encoding of JSON text.
    /// </summary>
    private static readonly UTF8Encoding StrictUtf8 = new UTF8Encoding(false, true);

    /// <summary>
    /// Encodes the <paramref name="value"/> to a new array.
    /// </summary>
    /// <exception cref="PacketException">The value can't be encoded.</exception>
    public static byte[] Encode<T, TCodec>(T value)
        where TCodec : IEncoder<T>
    {
        PacketWriter writer = new PacketWriter(PacketWriter.DefaultCapacity);
        try
        {
            TCodec.Write(ref writer, value, Codec.MaxLevels);
            return writer.Written.ToArray();
        }
        finally
        {
            writer.Dispose();
        }
    }

    /// <summary>
    /// Encodes the <paramref name="value"/> to the <paramref name="target"/>.
    /// </summary>
    /// <exception cref="PacketException">The value can't be encoded.</exception>
    public static void Encode<T, TCodec>(T value, IBufferWriter<byte> target)
        where TCodec : IEncoder<T>
    {
        ArgumentNullException.ThrowIfNull(target);
        PacketWriter writer = new PacketWriter(PacketWriter.DefaultCapacity);
        try
        {
            TCodec.Write(ref writer, value, Codec.MaxLevels);
            target.Write(writer.Written);
        }
        finally
        {
            writer.Dispose();
        }
    }

    /// <summary>
    /// Decodes a value from all of the <paramref name="source"/>.
    /// </summary>
    /// <exception cref="PacketException">The bytes aren't the one encoding of a value.</exception>
    public static T Decode<T, TCodec>(ReadOnlySpan<byte> source)
        where TCodec : ICodec<T>
    {
        return TCodec.Read(source, Codec.MaxLevels);
    }

    /// <summary>
    /// Validates all of the <paramref name="source"/>, which is valid when a value can be decoded from it.
    /// </summary>
    /// <exception cref="PacketException">The bytes aren't the one encoding of a value.</exception>
    public static void Validate<T, TRef, TCodec>(ReadOnlySpan<byte> source)
        where TCodec : IRefCodec<T, TRef>
    {
        TCodec.Validate(source, Codec.MaxLevels);
    }

    /// <summary>
    /// Gets the ref of all of the <paramref name="source"/>, which is validated like it is decoded.
    /// </summary>
    /// <exception cref="PacketException">The bytes aren't the one encoding of a value.</exception>
    public static TRef Ref<T, TRef, TCodec>(ReadOnlyMemory<byte> source)
        where TCodec : IRefCodec<T, TRef>
    {
        TCodec.Validate(source.Span, Codec.MaxLevels);
        return TCodec.ReadRef(source);
    }

    /// <summary>
    /// Copies the encoded <paramref name="source"/> to the <paramref name="target"/>.
    /// </summary>
    public static void Copy(ReadOnlySpan<byte> source, IBufferWriter<byte> target)
    {
        ArgumentNullException.ThrowIfNull(target);
        target.Write(source);
    }

    /// <summary>
    /// Gets the JSON text of the <paramref name="value"/>.
    /// </summary>
    /// <exception cref="PacketException">The value can't be written.</exception>
    public static string ToJson<T, TCodec>(T value)
        where TCodec : ICodec<T>
    {
        using JsonWriter writer = new JsonWriter();
        TCodec.WriteJson(writer, value, Codec.MaxLevels);
        return writer.ToString();
    }

    /// <summary>
    /// Reads a value from the JSON <paramref name="text"/>.
    /// </summary>
    /// <exception cref="PacketException">The text isn't the JSON text of a value.</exception>
    public static T FromJson<T, TCodec>(string text)
        where TCodec : ICodec<T>
    {
        ArgumentNullException.ThrowIfNull(text);
        byte[] json;
        try
        {
            json = StrictUtf8.GetBytes(text);
        }
        catch (EncoderFallbackException exception)
        {
            throw new PacketException(
                PacketError.InvalidJson,
                "the text has a surrogate that isn't in a pair",
                exception);
        }
        return FromJson<T, TCodec>(json);
    }

    /// <summary>
    /// Reads a value from the UTF-8 JSON <paramref name="json"/>.
    /// </summary>
    /// <exception cref="PacketException">The bytes aren't the JSON text of a value.</exception>
    public static T FromJson<T, TCodec>(ReadOnlySpan<byte> json)
        where TCodec : ICodec<T>
    {
        if (!System.Text.Unicode.Utf8.IsValid(json))
        {
            throw new PacketException(PacketError.InvalidJson, "the text isn't valid UTF-8");
        }
        Utf8JsonReader reader = new Utf8JsonReader(json, JsonRead.Options);
        try
        {
            JsonRead.Value(ref reader);
            T value = TCodec.ReadJson(ref reader, Codec.MaxLevels);
            if (reader.Read())
            {
                throw PacketException.Json("a value after the value");
            }
            return value;
        }
        catch (JsonException exception)
        {
            throw new PacketException(PacketError.InvalidJson, exception.Message, exception);
        }
    }

    /// <summary>
    /// Compares the values, where <c>null</c> is first.
    /// </summary>
    public static int Compare<T>(T? x, T? y)
        where T : class, IComparable<T>
    {
        if (x is null)
        {
            return y is null ? 0 : -1;
        }
        return x.CompareTo(y);
    }

    /// <summary>
    /// Compares the values by their encoded bytes, which is the order of messages and variants.
    /// </summary>
    /// <exception cref="PacketException">A value can't be encoded.</exception>
    public static int CompareEncoded<T, TCodec>(T x, T y)
        where TCodec : ICodec<T>
    {
        PacketWriter left = new PacketWriter(PacketWriter.DefaultCapacity);
        PacketWriter right = new PacketWriter(PacketWriter.DefaultCapacity);
        try
        {
            TCodec.Write(ref left, x, Codec.MaxLevels);
            TCodec.Write(ref right, y, Codec.MaxLevels);
            return left.Written.SequenceCompareTo(right.Written);
        }
        finally
        {
            left.Dispose();
            right.Dispose();
        }
    }
}
