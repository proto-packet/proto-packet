using System;
using System.Collections;
using System.Collections.Generic;
using System.Text;

namespace ProtoPacket;

/// <summary>
/// A compact list of bits.
/// </summary>
/// <remarks>
/// <list type="bullet">
/// <item>The bits are stored 8 to a byte, from the least significant bit of each.</item>
/// <item>Bitsets are ordered by their first different bit.</item>
/// <item>A bitset is before the longer bitsets that start with it.</item>
/// </list>
/// </remarks>
public sealed class Bitset : IEquatable<Bitset>, IComparable<Bitset>, IEnumerable<bool>
{
    /// <summary>
    /// The maximum number of bits a bitset can store without overflowing byte or index arithmetic.
    /// </summary>
    internal const int MaxBits = (int.MaxValue / 8) * 8;

    private byte[] _bytes;
    private int _count;

    /// <summary>
    /// Creates a new bitset without bits.
    /// </summary>
    public Bitset()
    {
        _bytes = [];
    }

    /// <summary>
    /// Creates a new bitset of the <paramref name="bits"/>.
    /// </summary>
    public Bitset(IEnumerable<bool> bits)
        : this()
    {
        ArgumentNullException.ThrowIfNull(bits);
        foreach (bool bit in bits)
        {
            Add(bit);
        }
    }

    /// <summary>
    /// Creates a new bitset of the first <paramref name="count"/> bits of the bytes.
    /// </summary>
    private Bitset(byte[] bytes, int count)
    {
        _bytes = bytes;
        _count = count;
    }

    /// <summary>
    /// Gets the number of bits.
    /// </summary>
    public int Count => _count;

    /// <summary>
    /// Gets or sets the bit at the <paramref name="index"/>.
    /// </summary>
    /// <exception cref="ArgumentOutOfRangeException">The index is past the bits.</exception>
    public bool this[int index]
    {
        get
        {
            CheckIndex(index);
            return (_bytes[index >> 3] & (1 << (index & 7))) != 0;
        }
        set
        {
            CheckIndex(index);
            if (value)
            {
                _bytes[index >> 3] |= (byte)(1 << (index & 7));
            }
            else
            {
                _bytes[index >> 3] &= (byte)~(1 << (index & 7));
            }
        }
    }

    /// <summary>
    /// Checks if two bitsets are equal.
    /// </summary>
    public static bool operator ==(Bitset? left, Bitset? right)
    {
        return left is null ? right is null : left.Equals(right);
    }

    /// <summary>
    /// Checks if two bitsets aren't equal.
    /// </summary>
    public static bool operator !=(Bitset? left, Bitset? right)
    {
        return !(left == right);
    }

    /// <summary>
    /// Checks if the <paramref name="left"/> bitset is before the <paramref name="right"/> one.
    /// </summary>
    public static bool operator <(Bitset? left, Bitset? right)
    {
        return Compare(left, right) < 0;
    }

    /// <summary>
    /// Checks if the <paramref name="left"/> bitset is at or before the other.
    /// </summary>
    public static bool operator <=(Bitset? left, Bitset? right)
    {
        return Compare(left, right) <= 0;
    }

    /// <summary>
    /// Checks if the <paramref name="left"/> bitset is after the <paramref name="right"/> one.
    /// </summary>
    public static bool operator >(Bitset? left, Bitset? right)
    {
        return Compare(left, right) > 0;
    }

    /// <summary>
    /// Checks if the <paramref name="left"/> bitset is at or after the other.
    /// </summary>
    public static bool operator >=(Bitset? left, Bitset? right)
    {
        return Compare(left, right) >= 0;
    }

    /// <summary>
    /// Adds the <paramref name="bit"/> after the last bit.
    /// </summary>
    /// <exception cref="InvalidOperationException">The bitset has reached its maximum size.</exception>
    public void Add(bool bit)
    {
        if (_count >= MaxBits)
        {
            throw new InvalidOperationException("a bitset cannot hold more bits");
        }
        int requiredBytes = (_count >> 3) + 1;
        if (requiredBytes > _bytes.Length)
        {
            int maxBytes = MaxBits >> 3;
            int grown = _bytes.Length >= maxBytes / 2 ? maxBytes : Math.Max(_bytes.Length * 2, 8);
            Array.Resize(ref _bytes, grown);
        }
        _count++;
        this[_count - 1] = bit;
    }

    /// <summary>
    /// Removes every bit.
    /// </summary>
    public void Clear()
    {
        _bytes.AsSpan().Clear();
        _count = 0;
    }

    /// <inheritdoc/>
    public bool Equals(Bitset? other)
    {
        return other is not null && other._count == _count && Bytes.SequenceEqual(other.Bytes);
    }

    /// <inheritdoc/>
    public override bool Equals(object? obj)
    {
        return obj is Bitset other && Equals(other);
    }

    /// <inheritdoc/>
    public override int GetHashCode()
    {
        HashCode hash = default;
        hash.Add(_count);
        hash.AddBytes(Bytes);
        return hash.ToHashCode();
    }

    /// <inheritdoc/>
    public int CompareTo(Bitset? other)
    {
        if (other is null)
        {
            return 1;
        }
        int count = Math.Min(_count, other._count);
        for (int index = 0; index < count; index++)
        {
            bool bit = this[index];
            if (bit != other[index])
            {
                return bit ? 1 : -1;
            }
        }
        return _count.CompareTo(other._count);
    }

    /// <summary>
    /// Gets the text of the bits, as 0s and 1s. (ex: <c>0110</c>)
    /// </summary>
    public override string ToString()
    {
        StringBuilder text = new StringBuilder(_count);
        foreach (bool bit in this)
        {
            text.Append(bit ? '1' : '0');
        }
        return text.ToString();
    }

    /// <inheritdoc/>
    public IEnumerator<bool> GetEnumerator()
    {
        for (int index = 0; index < _count; index++)
        {
            yield return this[index];
        }
    }

    /// <inheritdoc/>
    IEnumerator IEnumerable.GetEnumerator()
    {
        return GetEnumerator();
    }

    /// <summary>
    /// Compares the bitsets, where <c>null</c> is first.
    /// </summary>
    private static int Compare(Bitset? left, Bitset? right)
    {
        return left is null ? (right is null ? 0 : -1) : left.CompareTo(right);
    }

    /// <summary>
    /// Gets the bytes of the bits, without the unused bytes.
    /// </summary>
    private ReadOnlySpan<byte> Bytes => _bytes.AsSpan(0, (_count >> 3) + ((_count & 7) != 0 ? 1 : 0));

    /// <summary>
    /// Checks the <paramref name="index"/> is one of the bits.
    /// </summary>
    /// <exception cref="ArgumentOutOfRangeException">The index is past the bits.</exception>
    private void CheckIndex(int index)
    {
        ArgumentOutOfRangeException.ThrowIfGreaterThanOrEqual(
            (uint)index, (uint)_count, nameof(index));
    }

    /// <summary>
    /// Gets the encoded length of the bitset.
    /// </summary>
    /// <remarks>
    /// <list type="bullet">
    /// <item>A bitset is its bits and then a 1 bit, in the fewest bytes.</item>
    /// <item>A bitset without bits is no bytes.</item>
    /// </list>
    /// </remarks>
    internal int EncodedLength => _count == 0 ? 0 : (_count >> 3) + 1;

    /// <summary>
    /// Writes the encoding of the bitset to the <paramref name="target"/> of its encoded length.
    /// </summary>
    internal void Encode(Span<byte> target)
    {
        if (_count == 0)
        {
            return;
        }
        target.Clear();
        Bytes.CopyTo(target);
        target[_count >> 3] |= (byte)(1 << (_count & 7));
    }

    /// <summary>
    /// Decodes the bitset of the <paramref name="source"/>.
    /// </summary>
    /// <exception cref="PacketException">The end marker is invalid.</exception>
    internal static Bitset Decode(ReadOnlySpan<byte> source)
    {
        if (source.IsEmpty)
        {
            return new Bitset();
        }
        byte last = source[^1];
        if (last == 0 || (source.Length == 1 && last == 1))
        {
            throw new PacketException(PacketError.InvalidBitPadding);
        }
        if (source.Length > int.MaxValue / 8)
        {
            throw new PacketException(PacketError.TooLarge);
        }
        int marker = 31 - System.Numerics.BitOperations.LeadingZeroCount(last);
        int count = (source.Length - 1) * 8 + marker;
        byte[] bytes = source.ToArray();
        bytes[^1] &= (byte)~(1 << (count & 7));
        return new Bitset(bytes, count);
    }
}
