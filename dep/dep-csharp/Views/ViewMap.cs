using System;
using System.Collections;
using System.Collections.Generic;
using System.Diagnostics.CodeAnalysis;

namespace ProtoPacket;

/// <summary>
/// The entries of a map view mapped to their view types when they are used.
/// </summary>
/// <typeparam name="TKey">The native type of the keys for lookups.</typeparam>
/// <typeparam name="TKeySource">The source view type of the keys.</typeparam>
/// <typeparam name="TValueSource">The source view type of the values.</typeparam>
/// <typeparam name="TKeyView">The target view type of the keys.</typeparam>
/// <typeparam name="TValueView">The target view type of the values.</typeparam>
public sealed class ViewMap<TKey, TKeySource, TValueSource, TKeyView, TValueView>(
    IMapView<TKey, TKeySource, TValueSource> source,
    Func<TKeySource, TKeyView> keyView,
    Func<TValueSource, TValueView> valueView)
    : IMapView<TKey, TKeyView, TValueView>
{
    /// <inheritdoc/>
    public int Count => source.Count;

    /// <inheritdoc/>
    public TValueView this[TKey key] => valueView(source[key]);

    /// <inheritdoc/>
    public bool ContainsKey(TKey key)
    {
        return source.ContainsKey(key);
    }

    /// <inheritdoc/>
    public bool TryGetValue(TKey key, [MaybeNullWhen(false)] out TValueView value)
    {
        if (source.TryGetValue(key, out TValueSource? found))
        {
            value = valueView(found);
            return true;
        }
        value = default;
        return false;
    }

    /// <inheritdoc/>
    public IEnumerator<KeyValuePair<TKeyView, TValueView>> GetEnumerator()
    {
        foreach (KeyValuePair<TKeySource, TValueSource> entry in source)
        {
            yield return new KeyValuePair<TKeyView, TValueView>(
                keyView(entry.Key), valueView(entry.Value));
        }
    }

    /// <inheritdoc/>
    IEnumerator IEnumerable.GetEnumerator()
    {
        return GetEnumerator();
    }
}
