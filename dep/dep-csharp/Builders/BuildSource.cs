using System;
using System.Collections.Generic;

namespace ProtoPacket;

/// <summary>
/// The elements of a collection of a builder, which are copied out when it is written.
/// </summary>
internal abstract class BuildSource<T>
{
    /// <summary>
    /// Gets the number of elements.
    /// </summary>
    public abstract int Count { get; }

    /// <summary>
    /// Copies the elements to the <paramref name="target"/>, which has room for them.
    /// </summary>
    /// <returns>The number of elements.</returns>
    public abstract int CopyTo(Span<T> target);
}

/// <summary>
/// The elements of a collection of the program.
/// </summary>
internal sealed class CollectionSource<T>(IReadOnlyCollection<T> items) : BuildSource<T>
{
    /// <inheritdoc/>
    public override int Count => items.Count;

    /// <inheritdoc/>
    public override int CopyTo(Span<T> target)
    {
        int index = 0;
        foreach (T item in items)
        {
            target[index++] = item;
        }
        return index;
    }
}

/// <summary>
/// The elements of a collection of the program, each mapped by a function when it is copied.
/// </summary>
internal sealed class MappedSource<TSource, T>(IReadOnlyCollection<TSource> items, Func<TSource, T> map)
    : BuildSource<T>
{
    /// <inheritdoc/>
    public override int Count => items.Count;

    /// <inheritdoc/>
    public override int CopyTo(Span<T> target)
    {
        int index = 0;
        foreach (TSource item in items)
        {
            target[index++] = map(item);
        }
        return index;
    }
}
