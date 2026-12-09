using System;
using System.Text.Json;

namespace ProtoPacket.Codecs;

/// <summary>
/// The codec of an array of <c>u8</c> values of a fixed length, which are its bytes.
/// </summary>
/// <remarks>
/// In JSON, a value is its padded base-64 text.
/// </remarks>
public readonly struct ByteArrayCodec<TLength> : IRefCodec<byte[], ReadOnlyMemory<byte>>
    where TLength : IArrayLength
{
    /// <inheritdoc/>
    public static int Size => TLength.Length;

    /// <inheritdoc/>
    public static void Write(ref PacketWriter writer, byte[] value, int levels)
    {
        CheckLength(value.Length);
        writer.WriteBytes(value);
    }

    /// <inheritdoc/>
    public static byte[] Read(ReadOnlySpan<byte> source, int levels)
    {
        Check.Exact(source, TLength.Length);
        return source.ToArray();
    }

    /// <inheritdoc/>
    public static void Validate(ReadOnlySpan<byte> source, int levels)
    {
        Check.Exact(source, TLength.Length);
    }

    /// <inheritdoc/>
    public static ReadOnlyMemory<byte> ReadRef(ReadOnlyMemory<byte> source)
    {
        return source;
    }

    /// <inheritdoc/>
    public static int Compare(byte[] x, byte[] y)
    {
        return BytesCodec.Compare(x, y);
    }

    /// <inheritdoc/>
    public static bool AreEqual(byte[] x, byte[] y)
    {
        return BytesCodec.AreEqual(x, y);
    }

    /// <inheritdoc/>
    public static int Hash(byte[] value)
    {
        return BytesCodec.Hash(value);
    }

    /// <inheritdoc/>
    public static void WriteJson(JsonWriter writer, byte[] value, int levels)
    {
        CheckLength(value.Length);
        writer.Base64(value);
    }

    /// <inheritdoc/>
    public static byte[] ReadJson(ref Utf8JsonReader reader, int levels)
    {
        byte[] value = JsonRead.Bytes(ref reader);
        if (value.Length != TLength.Length)
        {
            throw PacketException.Json($"expected {TLength.Length} bytes, got {value.Length}");
        }
        return value;
    }

    /// <summary>
    /// Checks the <paramref name="length"/> of an array is the length of the type.
    /// </summary>
    private static void CheckLength(int length)
    {
        if (length != TLength.Length)
        {
            throw new PacketException(
                PacketError.InvalidArray,
                $"expected an array of {TLength.Length} bytes, got {length}");
        }
    }
}
