using System;

namespace ProtoPacket.Codecs;

/// <summary>
/// The encoder of an array of <c>u8</c> values of a fixed length, from any memory.
/// </summary>
/// <remarks>
/// The encoding is that of <see cref="ByteArrayCodec{TLength}"/>.
/// </remarks>
public readonly struct ByteArrayEncoder<TLength> : IEncoder<ReadOnlyMemory<byte>>
    where TLength : IArrayLength
{
    /// <inheritdoc/>
    public static int Size => TLength.Length;

    /// <inheritdoc/>
    public static void Write(ref PacketWriter writer, ReadOnlyMemory<byte> value, int levels)
    {
        if (value.Length != TLength.Length)
        {
            throw new PacketException(
                PacketError.InvalidArray,
                $"expected an array of {TLength.Length} bytes, got {value.Length}");
        }
        writer.WriteBytes(value.Span);
    }
}
