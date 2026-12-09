using System;
using System.Collections;
using System.Collections.Generic;

namespace ProtoPacket;

/// <summary>
/// The elements of a list as views, each mapped from an element of the list when it is used.
/// </summary>
/// <remarks>
/// A view of a list whose elements aren't already of the view type is such a list.
/// </remarks>
public sealed class ViewList<TSource, TView>(IReadOnlyList<TSource> source, Func<TSource, TView> view)
    : IReadOnlyList<TView>
{
    /// <inheritdoc/>
    public int Count => source.Count;

    /// <inheritdoc/>
    public TView this[int index] => view(source[index]);

    /// <inheritdoc/>
    public IEnumerator<TView> GetEnumerator()
    {
        foreach (TSource item in source)
        {
            yield return view(item);
        }
    }

    /// <inheritdoc/>
    IEnumerator IEnumerable.GetEnumerator()
    {
        return GetEnumerator();
    }
}
