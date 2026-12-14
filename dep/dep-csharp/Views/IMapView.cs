using System.Collections.Generic;
using System.Diagnostics.CodeAnalysis;

namespace ProtoPacket;

/// <summary>
/// A read-only view of a map, with lookups by key.
/// </summary>
/// <typeparam name="TKey">The native type of the keys for lookups.</typeparam>
/// <typeparam name="TKeyView">The view type of the keys when iterating.</typeparam>
/// <typeparam name="TValueView">The view type of the values.</typeparam>
public interface IMapView<TKey, TKeyView, TValueView>
    : IReadOnlyCollection<KeyValuePair<TKeyView, TValueView>>
{
    /// <summary>
    /// Gets the view of the value of the <paramref name="key"/>.
    /// </summary>
    /// <exception cref="KeyNotFoundException">The map has no such key.</exception>
    TValueView this[TKey key] { get; }

    /// <summary>
    /// Checks if the map has the <paramref name="key"/>.
    /// </summary>
    bool ContainsKey(TKey key);

    /// <summary>
    /// Gets the view of the value of the <paramref name="key"/>. Returns <c>false</c> if there is none.
    /// </summary>
    bool TryGetValue(TKey key, [MaybeNullWhen(false)] out TValueView value);
}
