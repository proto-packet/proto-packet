using System;
using System.Buffers.Binary;
using System.Text.Json;

namespace ProtoPacket.Codecs;

/// <summary>
/// The codec of a <c>i32</c>, which is little-endian. In JSON, it is a number.
/// </summary>
public readonly struct I32Codec : ICodec<int>
{
    /// <inheritdoc/>
    public static int Size => 4;

    /// <inheritdoc/>
    public static bool IsPlain => BitConverter.IsLittleEndian;

    /// <inheritdoc/>
    public static bool IsTextKey => true;

    /// <inheritdoc/>
    public static void Write(ref PacketWriter writer, int value, int levels)
    {
        writer.WriteU32((uint)value);
    }

    /// <inheritdoc/>
    public static int Read(ReadOnlySpan<byte> source, int levels)
    {
        Check.Exact(source, 4);
        return BinaryPrimitives.ReadInt32LittleEndian(source);
    }

    /// <inheritdoc/>
    public static int Compare(int x, int y)
    {
        return x.CompareTo(y);
    }

    /// <inheritdoc/>
    public static bool AreEqual(int x, int y)
    {
        return x == y;
    }

    /// <inheritdoc/>
    public static int Hash(int value)
    {
        return value.GetHashCode();
    }

    /// <inheritdoc/>
    public static void WriteJson(JsonWriter writer, int value, int levels)
    {
        writer.Number(value);
    }

    /// <inheritdoc/>
    public static int ReadJson(ref Utf8JsonReader reader, int levels)
    {
        return (int)JsonRead.SmallInteger(ref reader, int.MinValue, int.MaxValue);
    }

    /// <inheritdoc/>
    public static void WriteKey(JsonWriter writer, int value)
    {
        writer.NameNumber(value);
    }

    /// <inheritdoc/>
    public static int ReadKey(ReadOnlySpan<byte> key)
    {
        return (int)JsonRead.SmallIntegerKey(key, int.MinValue, int.MaxValue);
    }
}
