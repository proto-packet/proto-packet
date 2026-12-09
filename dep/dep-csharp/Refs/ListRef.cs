using System;
using System.Collections;
using System.Collections.Generic;
using ProtoPacket.Codecs;

namespace ProtoPacket;

/// <summary>
/// The refs of the elements of a list or an array, each read from its valid bytes when it is used.
/// </summary>
/// <typeparam name="T">The type of the elements.</typeparam>
/// <typeparam name="TRef">The type of the refs of the elements.</typeparam>
/// <typeparam name="TCodec">The ref codec of the elements.</typeparam>
public readonly struct ListRef<T, TRef, TCodec> : IReadOnlyList<TRef>
    where TCodec : IRefCodec<T, TRef>
{
    private readonly ReadOnlyMemory<byte> _elements;
    private readonly int _count;
    private readonly bool _isEnded;

    /// <summary>
    /// Creates a new ref of the <paramref name="elements"/>, which have an end list if <paramref name="isEnded"/>.
    /// </summary>
    private ListRef(ReadOnlyMemory<byte> elements, int count, bool isEnded)
    {
        _elements = elements;
        _count = count;
        _isEnded = isEnded;
    }

    /// <summary>
    /// Gets the number of elements.
    /// </summary>
    public int Count => _count;

    /// <summary>
    /// Gets the ref of the element at the <paramref name="index"/>.
    /// </summary>
    /// <exception cref="ArgumentOutOfRangeException">The index isn't of an element.</exception>
    public TRef this[int index]
    {
        get
        {
            CheckIndex(index);
            if (TCodec.IsBit)
            {
                return TCodec.ReadRefBit(Bit(index));
            }
            return TCodec.ReadRef(Element(index));
        }
    }

    /// <summary>
    /// Gets an enumerator of the refs of the elements.
    /// </summary>
    public ListRefEnumerator<T, TRef, TCodec> GetEnumerator()
    {
        return new ListRefEnumerator<T, TRef, TCodec>(this);
    }

    /// <inheritdoc/>
    IEnumerator<TRef> IEnumerable<TRef>.GetEnumerator()
    {
        return GetEnumerator();
    }

    /// <inheritdoc/>
    IEnumerator IEnumerable.GetEnumerator()
    {
        return GetEnumerator();
    }

    /// <summary>
    /// Creates a new ref of the elements of the valid list of the <paramref name="source"/>.
    /// </summary>
    internal static ListRef<T, TRef, TCodec> OfList(ReadOnlyMemory<byte> source)
    {
        int count = Elements.ListCount<T, TCodec>(source.Span);
        if (TCodec.IsBit || TCodec.Size > 0 || count == 0)
        {
            return new ListRef<T, TRef, TCodec>(source, count, false);
        }
        return new ListRef<T, TRef, TCodec>(source[Elements.CountSize..], count, true);
    }

    /// <summary>
    /// Creates a new ref of the <paramref name="count"/> of elements of the valid array of the <paramref name="source"/>.
    /// </summary>
    internal static ListRef<T, TRef, TCodec> OfArray(ReadOnlyMemory<byte> source, int count)
    {
        bool isEnded = !TCodec.IsBit && TCodec.Size < 0 && count > 0;
        return new ListRef<T, TRef, TCodec>(source, count, isEnded);
    }

    /// <summary>
    /// Decodes the element at the <paramref name="index"/>.
    /// </summary>
    internal T Decode(int index)
    {
        if (TCodec.IsBit)
        {
            return TCodec.FromBit(Bit(index));
        }
        return TCodec.Read(Element(index).Span, Codec.MaxLevels);
    }

    /// <summary>
    /// Gets the bit of the bit element at the <paramref name="index"/>.
    /// </summary>
    private bool Bit(int index)
    {
        return (_elements.Span[index >> 3] & (1 << (index & 7))) != 0;
    }

    /// <summary>
    /// Gets the bytes of the element at the <paramref name="index"/>, which isn't a bit.
    /// </summary>
    private ReadOnlyMemory<byte> Element(int index)
    {
        if (_isEnded)
        {
            return Ends.Slice(_elements, _count, index);
        }
        int size = TCodec.Size;
        return _elements.Slice(index * size, size);
    }

    /// <summary>
    /// Checks the <paramref name="index"/> is of an element.
    /// </summary>
    private void CheckIndex(int index)
    {
        if ((uint)index >= (uint)_count)
        {
            throw new ArgumentOutOfRangeException(nameof(index));
        }
    }
}
