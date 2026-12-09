using System;
using System.Collections;
using System.Collections.Generic;

namespace ProtoPacket;

/// <summary>
/// The elements of a collection as views, each mapped from an element of the collection when it is used.
/// </summary>
/// <remarks>
/// A view of a set or a map whose elements aren't already of the view type is such a collection.
/// </remarks>
public sealed class ViewCollection<TSource, TView>(
    IReadOnlyCollection<TSource> source, Func<TSource, TView> view)
    : IReadOnlyCollection<TView>
{
    /// <inheritdoc/>
    public int Count => source.Count;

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
