using System.Collections;
using System.Collections.Generic;
using ProtoPacket.Codecs;

namespace ProtoPacket;

/// <summary>
/// The refs of the elements of a set, which are strictly increasing in the order of their codec.
/// </summary>
/// <typeparam name="T">The type of the elements.</typeparam>
/// <typeparam name="TRef">The type of the refs of the elements.</typeparam>
/// <typeparam name="TCodec">The ref codec of the elements.</typeparam>
public readonly struct SetRef<T, TRef, TCodec> : IReadOnlyCollection<TRef>
    where TCodec : IRefCodec<T, TRef>
{
    private readonly ListRef<T, TRef, TCodec> _elements;

    /// <summary>
    /// Creates a new set of the <paramref name="elements"/>.
    /// </summary>
    internal SetRef(ListRef<T, TRef, TCodec> elements)
    {
        _elements = elements;
    }

    /// <summary>
    /// Gets the number of elements.
    /// </summary>
    public int Count => _elements.Count;

    /// <summary>
    /// Gets the ref of the element at the <paramref name="index"/>, in the order of the codec.
    /// </summary>
    public TRef this[int index] => _elements[index];

    /// <summary>
    /// Checks if the set has the <paramref name="value"/>.
    /// </summary>
    /// <remarks>
    /// The elements are searched in their order, and decoded to be compared.
    /// </remarks>
    public bool Contains(T value)
    {
        return Search.Find<T, TRef, TCodec>(_elements, value) >= 0;
    }

    /// <summary>
    /// Gets an enumerator of the refs of the elements, in the order of the codec.
    /// </summary>
    public ListRefEnumerator<T, TRef, TCodec> GetEnumerator()
    {
        return _elements.GetEnumerator();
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
}
