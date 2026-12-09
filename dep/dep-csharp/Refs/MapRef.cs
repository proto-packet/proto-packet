using System.Collections;
using System.Collections.Generic;
using System.Diagnostics.CodeAnalysis;
using ProtoPacket.Codecs;

namespace ProtoPacket;

/// <summary>
/// The refs of the entries of a map, whose keys are strictly increasing in the order of their codec.
/// </summary>
/// <typeparam name="TKey">The type of the keys.</typeparam>
/// <typeparam name="TKeyRef">The type of the refs of the keys.</typeparam>
/// <typeparam name="TKeyCodec">The ref codec of the keys.</typeparam>
/// <typeparam name="TValue">The type of the values.</typeparam>
/// <typeparam name="TValueRef">The type of the refs of the values.</typeparam>
/// <typeparam name="TValueCodec">The ref codec of the values.</typeparam>
public readonly struct MapRef<TKey, TKeyRef, TKeyCodec, TValue, TValueRef, TValueCodec>
    : IReadOnlyCollection<KeyValuePair<TKeyRef, TValueRef>>
    where TKeyCodec : IRefCodec<TKey, TKeyRef>
    where TValueCodec : IRefCodec<TValue, TValueRef>
{
    /// <summary>
    /// Creates a new map of the <paramref name="keys"/> and their <paramref name="values"/>.
    /// </summary>
    internal MapRef(
        ListRef<TKey, TKeyRef, TKeyCodec> keys, ListRef<TValue, TValueRef, TValueCodec> values)
    {
        Keys = keys;
        Values = values;
    }

    /// <summary>
    /// Gets the number of entries.
    /// </summary>
    public int Count => Keys.Count;

    /// <summary>
    /// Gets the refs of the keys, in the order of their codec.
    /// </summary>
    public ListRef<TKey, TKeyRef, TKeyCodec> Keys { get; }

    /// <summary>
    /// Gets the refs of the values, in the order of their keys.
    /// </summary>
    public ListRef<TValue, TValueRef, TValueCodec> Values { get; }

    /// <summary>
    /// Gets the ref of the value of the <paramref name="key"/>.
    /// </summary>
    /// <exception cref="KeyNotFoundException">The map has no such key.</exception>
    public TValueRef this[TKey key]
    {
        get
        {
            if (!TryGetValue(key, out TValueRef? value))
            {
                throw new KeyNotFoundException();
            }
            return value;
        }
    }

    /// <summary>
    /// Checks if the map has the <paramref name="key"/>.
    /// </summary>
    public bool ContainsKey(TKey key)
    {
        return Search.Find<TKey, TKeyRef, TKeyCodec>(Keys, key) >= 0;
    }

    /// <summary>
    /// Gets the ref of the value of the <paramref name="key"/>. Returns <c>false</c> if there is none.
    /// </summary>
    /// <remarks>
    /// The keys are searched in their order, and decoded to be compared.
    /// </remarks>
    public bool TryGetValue(TKey key, [MaybeNullWhen(false)] out TValueRef value)
    {
        int index = Search.Find<TKey, TKeyRef, TKeyCodec>(Keys, key);
        if (index < 0)
        {
            value = default;
            return false;
        }
        value = Values[index];
        return true;
    }

    /// <summary>
    /// Gets an enumerator of the refs of the entries, in the order of their keys.
    /// </summary>
    public IEnumerator<KeyValuePair<TKeyRef, TValueRef>> GetEnumerator()
    {
        for (int index = 0; index < Keys.Count; index++)
        {
            yield return new KeyValuePair<TKeyRef, TValueRef>(Keys[index], Values[index]);
        }
    }

    /// <inheritdoc/>
    IEnumerator IEnumerable.GetEnumerator()
    {
        return GetEnumerator();
    }
}
