using System;
using System.Buffers;
using System.Buffers.Binary;
using System.Text.Unicode;

namespace ProtoPacket.Codecs;

/// <summary>
/// A writer of encoded bytes, into a buffer from the shared pool that grows as it fills.
/// </summary>
/// <remarks>
/// <list type="bullet">
/// <item>A value is written in one pass. An end is set after its value is written.</item>
/// <item>A span of the buffer is only good until the next write, since the buffer can move.</item>
/// <item>The writer returns its buffer to the pool when it is disposed.</item>
/// </list>
/// </remarks>
public ref struct PacketWriter
{
    /// <summary>
    /// The capacity of a new writer.
    /// </summary>
    public const int DefaultCapacity = 256;

    /// <summary>
    /// The length of a text whose UTF-8 bytes are counted before they are written.
    /// </summary>
    /// <remarks>
    /// A shorter text is given room for 3 bytes per UTF-16 unit, the most there can be.
    /// </remarks>
    private const int LargeText = 1 << 20;

    private byte[] _buffer;
    private int _position;

    /// <summary>
    /// Creates a new writer with the <paramref name="capacity"/>.
    /// </summary>
    public PacketWriter(int capacity)
    {
        _buffer = ArrayPool<byte>.Shared.Rent(Math.Max(capacity, 1));
        _position = 0;
    }

    /// <summary>
    /// Gets the number of bytes written.
    /// </summary>
    public readonly int Position => _position;

    /// <summary>
    /// Gets the bytes written.
    /// </summary>
    public readonly ReadOnlySpan<byte> Written => _buffer.AsSpan(0, _position);

    /// <summary>
    /// Writes the <paramref name="size"/> of bytes later, and gets their span.
    /// </summary>
    public Span<byte> Reserve(int size)
    {
        if (_buffer.Length - _position < size)
        {
            Grow(size);
        }
        Span<byte> span = _buffer.AsSpan(_position, size);
        _position += size;
        return span;
    }

    /// <summary>
    /// Writes the byte.
    /// </summary>
    public void WriteByte(byte value)
    {
        if (_position == _buffer.Length)
        {
            Grow(1);
        }
        _buffer[_position] = value;
        _position++;
    }

    /// <summary>
    /// Writes the little-endian <see cref="ushort"/>.
    /// </summary>
    public void WriteU16(ushort value)
    {
        BinaryPrimitives.WriteUInt16LittleEndian(Reserve(2), value);
    }

    /// <summary>
    /// Writes the little-endian <see cref="uint"/>.
    /// </summary>
    public void WriteU32(uint value)
    {
        BinaryPrimitives.WriteUInt32LittleEndian(Reserve(4), value);
    }

    /// <summary>
    /// Writes the little-endian <see cref="ulong"/>.
    /// </summary>
    public void WriteU64(ulong value)
    {
        BinaryPrimitives.WriteUInt64LittleEndian(Reserve(8), value);
    }

    /// <summary>
    /// Writes the little-endian <see cref="UInt128"/>.
    /// </summary>
    public void WriteU128(UInt128 value)
    {
        BinaryPrimitives.WriteUInt128LittleEndian(Reserve(16), value);
    }

    /// <summary>
    /// Writes the <paramref name="count"/> of zeros.
    /// </summary>
    public void WriteZeros(int count)
    {
        Reserve(count).Clear();
    }

    /// <summary>
    /// Writes the <paramref name="bytes"/>.
    /// </summary>
    public void WriteBytes(ReadOnlySpan<byte> bytes)
    {
        bytes.CopyTo(Reserve(bytes.Length));
    }

    /// <summary>
    /// Writes the UTF-8 bytes of the <paramref name="text"/>.
    /// </summary>
    /// <exception cref="PacketException">The text has a surrogate that isn't in a pair.</exception>
    public void WriteUtf8(string text)
    {
        ReadOnlySpan<char> chars = text.AsSpan();
        int most = chars.Length <= LargeText
            ? chars.Length * 3
            : System.Text.Encoding.UTF8.GetByteCount(chars);
        if (_buffer.Length - _position < most)
        {
            Grow(most);
        }
        OperationStatus status = Utf8.FromUtf16(
            chars,
            _buffer.AsSpan(_position),
            out _,
            out int written,
            replaceInvalidSequences: false);
        if (status != OperationStatus.Done)
        {
            throw new PacketException(PacketError.InvalidUtf8);
        }
        _position += written;
    }

    /// <summary>
    /// Sets the end at the <paramref name="index"/> of the end list at the offset of the ends.
    /// </summary>
    /// <remarks>
    /// The end is where the bytes written so far end, from the start of the end list.
    /// </remarks>
    public readonly void SetEnd(int ends, int index)
    {
        Span<byte> target = _buffer.AsSpan(ends + Codec.EndSize * index, Codec.EndSize);
        BinaryPrimitives.WriteUInt32LittleEndian(target, (uint)(_position - ends));
    }

    /// <summary>
    /// Sets the little-endian <see cref="uint"/> at the <paramref name="offset"/>.
    /// </summary>
    public readonly void SetU32(int offset, uint value)
    {
        BinaryPrimitives.WriteUInt32LittleEndian(_buffer.AsSpan(offset, 4), value);
    }

    /// <summary>
    /// Returns the buffer to the pool.
    /// </summary>
    public void Dispose()
    {
        byte[] buffer = _buffer;
        _buffer = [];
        _position = 0;
        if (buffer.Length > 0)
        {
            ArrayPool<byte>.Shared.Return(buffer);
        }
    }

    /// <summary>
    /// Grows the buffer so the <paramref name="size"/> of bytes fits after the position.
    /// </summary>
    /// <exception cref="PacketException">The bytes would be larger than an array.</exception>
    private void Grow(int size)
    {
        long needed = (long)_position + size;
        if (needed > Array.MaxLength)
        {
            throw new PacketException(PacketError.TooLarge);
        }
        long doubled = Math.Min((long)_buffer.Length * 2, Array.MaxLength);
        byte[] buffer = ArrayPool<byte>.Shared.Rent((int)Math.Max(needed, doubled));
        _buffer.AsSpan(0, _position).CopyTo(buffer);
        if (_buffer.Length > 0)
        {
            ArrayPool<byte>.Shared.Return(_buffer);
        }
        _buffer = buffer;
    }
}
