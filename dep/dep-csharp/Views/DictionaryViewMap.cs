using System;
using System.Collections;
using System.Collections.Generic;
using System.Diagnostics.CodeAnalysis;

namespace ProtoPacket;

/// <summary>
/// A map view backed by a native dictionary whose keys and values are already of the view types.
/// </summary>
/// <typeparam name="TKey">The type of the keys.</typeparam>
/// <typeparam name="TValue">The type of the values.</typeparam>
public sealed class DictionaryViewMap<TKey, TValue>(IReadOnlyDictionary<TKey, TValue> source)
    : IMapView<TKey, TKey, TValue>
{
    /// <inheritdoc/>
    public int Count => source.Count;

    /// <inheritdoc/>
    public TValue this[TKey key] => source[key];

    /// <inheritdoc/>
    public bool ContainsKey(TKey key)
    {
        return source.ContainsKey(key);
    }

    /// <inheritdoc/>
    public bool TryGetValue(TKey key, [MaybeNullWhen(false)] out TValue value)
    {
        return source.TryGetValue(key, out value);
    }

    /// <inheritdoc/>
    public IEnumerator<KeyValuePair<TKey, TValue>> GetEnumerator()
    {
        return source.GetEnumerator();
    }

    /// <inheritdoc/>
    IEnumerator IEnumerable.GetEnumerator()
    {
        return GetEnumerator();
    }
}

/// <summary>
/// A map view backed by a native dictionary whose keys or values are mapped to views when used.
/// </summary>
/// <typeparam name="TKey">The native type of the keys.</typeparam>
/// <typeparam name="TValue">The native type of the values.</typeparam>
/// <typeparam name="TKeyView">The view type of the keys.</typeparam>
/// <typeparam name="TValueView">The view type of the values.</typeparam>
public sealed class DictionaryViewMap<TKey, TValue, TKeyView, TValueView>(
    IReadOnlyDictionary<TKey, TValue> source,
    Func<TKey, TKeyView> keyView,
    Func<TValue, TValueView> valueView)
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
        if (source.TryGetValue(key, out TValue? found))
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
        foreach (KeyValuePair<TKey, TValue> entry in source)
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
