using System;
using System.Text.Json;

namespace ProtoPacket.Codecs;

/// <summary>
/// The codec of a list of <c>u8</c> values, which are its bytes.
/// </summary>
/// <remarks>
/// In JSON, a value is its padded base-64 text.
/// </remarks>
public readonly struct BytesCodec : IRefCodec<byte[], ReadOnlyMemory<byte>>
{
    /// <inheritdoc/>
    public static int Size => Codec.VariableSize;

    /// <inheritdoc/>
    public static void Write(ref PacketWriter writer, byte[] value, int levels)
    {
        writer.WriteBytes(value);
    }

    /// <inheritdoc/>
    public static byte[] Read(ReadOnlySpan<byte> source, int levels)
    {
        return source.ToArray();
    }

    /// <inheritdoc/>
    public static void Validate(ReadOnlySpan<byte> source, int levels)
    {
    }

    /// <inheritdoc/>
    public static ReadOnlyMemory<byte> ReadRef(ReadOnlyMemory<byte> source)
    {
        return source;
    }

    /// <inheritdoc/>
    public static int Compare(byte[] x, byte[] y)
    {
        return x.AsSpan().SequenceCompareTo(y);
    }

    /// <inheritdoc/>
    public static bool AreEqual(byte[] x, byte[] y)
    {
        return x.AsSpan().SequenceEqual(y);
    }

    /// <inheritdoc/>
    public static int Hash(byte[] value)
    {
        HashCode hash = default;
        hash.AddBytes(value);
        return hash.ToHashCode();
    }

    /// <inheritdoc/>
    public static void WriteJson(JsonWriter writer, byte[] value, int levels)
    {
        writer.Base64(value);
    }

    /// <inheritdoc/>
    public static byte[] ReadJson(ref Utf8JsonReader reader, int levels)
    {
        return JsonRead.Bytes(ref reader);
    }
}
