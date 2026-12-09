using System;

namespace ProtoPacket.Codecs;

/// <summary>
/// The encoder of a list of <c>u8</c> values from any memory, which are written as they are.
/// </summary>
/// <remarks>
/// The encoding is that of <see cref="BytesCodec"/>.
/// </remarks>
public readonly struct BytesEncoder : IEncoder<ReadOnlyMemory<byte>>
{
    /// <inheritdoc/>
    public static int Size => Codec.VariableSize;

    /// <inheritdoc/>
    public static void Write(ref PacketWriter writer, ReadOnlyMemory<byte> value, int levels)
    {
        writer.WriteBytes(value.Span);
    }
}
