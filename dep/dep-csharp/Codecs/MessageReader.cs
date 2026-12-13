using System;
using System.Buffers.Binary;
using System.Numerics;

namespace ProtoPacket.Codecs;

/// <summary>
/// The reader of the fields of a message. (see <see cref="MessageWriter"/>)
/// </summary>
public ref struct MessageReader
{
    private readonly ReadOnlySpan<byte> _source;
    private readonly int _low;
    private readonly int _count;
    private readonly int _ends;
    private ulong _bits;
    private int _index;
    private int _start;
    private ushort _tag;

    /// <summary>
    /// Creates a new reader of the message of the <paramref name="source"/>.
    /// </summary>
    /// <exception cref="PacketException">The header isn't valid.</exception>
    public MessageReader(ReadOnlySpan<byte> source)
    {
        _source = source;
        if (source.IsEmpty)
        {
            return;
        }
        Check.AtLeast(source, MessageWriter.HighTagsOffset);
        int high = BinaryPrimitives.ReadUInt16LittleEndian(source);
        if (high > ushort.MaxValue - MessageWriter.BitTags)
        {
            throw new PacketException(PacketError.InvalidMessage);
        }
        _bits = BinaryPrimitives.ReadUInt64LittleEndian(source[2..]);
        _low = BitOperations.PopCount(_bits);
        _count = _low + high;
        if (_count == 0)
        {
            throw new PacketException(PacketError.InvalidMessage);
        }
        _ends = MessageWriter.HighTagsOffset + 2 * high;
        _start = _ends + Codec.EndSize * (_count - 1);
        Check.AtLeast(source, _start);
    }

    /// <summary>
    /// Reads the next field. Returns <c>false</c> after the last.
    /// </summary>
    /// <exception cref="PacketException">The tag or the end of the field isn't valid.</exception>
    public bool Next(out ushort tag, out ReadOnlySpan<byte> value)
    {
        value = default;
        tag = 0;
        if (_index == _count)
        {
            return false;
        }
        if (_bits != 0)
        {
            tag = (ushort)(BitOperations.TrailingZeroCount(_bits) + 1);
            _bits &= _bits - 1;
        }
        else
        {
            int offset = MessageWriter.HighTagsOffset + 2 * (_index - _low);
            tag = BinaryPrimitives.ReadUInt16LittleEndian(_source[offset..]);
            if (tag <= Math.Max(_tag, (ushort)MessageWriter.BitTags))
            {
                throw new PacketException(PacketError.InvalidMessage);
            }
        }
        long end = _index + 1 == _count
            ? _source.Length
            : _ends + (long)BinaryPrimitives.ReadUInt32LittleEndian(
                _source[(_ends + Codec.EndSize * _index)..]);
        if (end < _start || end > _source.Length)
        {
            throw new PacketException(PacketError.InvalidEnd);
        }
        value = _source[_start..(int)end];
        _tag = tag;
        _start = (int)end;
        _index++;
        return true;
    }
}
