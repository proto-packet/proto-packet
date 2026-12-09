using System.Collections;
using System.Collections.Generic;
using ProtoPacket.Codecs;

namespace ProtoPacket;

/// <summary>
/// The enumerator of the refs of a <see cref="ListRef{T, TRef, TCodec}"/>.
/// </summary>
public struct ListRefEnumerator<T, TRef, TCodec> : IEnumerator<TRef>
    where TCodec : IRefCodec<T, TRef>
{
    private readonly ListRef<T, TRef, TCodec> _list;
    private int _index;

    /// <summary>
    /// Creates a new enumerator before the first ref of the <paramref name="list"/>.
    /// </summary>
    internal ListRefEnumerator(ListRef<T, TRef, TCodec> list)
    {
        _list = list;
        _index = -1;
        Current = default!;
    }

    /// <inheritdoc/>
    public TRef Current { get; private set; }

    /// <inheritdoc/>
    readonly object? IEnumerator.Current => Current;

    /// <inheritdoc/>
    public bool MoveNext()
    {
        if (_index + 1 >= _list.Count)
        {
            _index = _list.Count;
            return false;
        }
        _index++;
        Current = _list[_index];
        return true;
    }

    /// <inheritdoc/>
    public void Reset()
    {
        _index = -1;
        Current = default!;
    }

    /// <inheritdoc/>
    public readonly void Dispose()
    {
    }
}
