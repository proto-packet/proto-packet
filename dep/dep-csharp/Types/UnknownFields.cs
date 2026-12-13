using System;
using System.Collections;
using System.Collections.Generic;
using System.Diagnostics.CodeAnalysis;

namespace ProtoPacket;

/// <summary>
/// The fields of a message that its type doesn't know, by tag number, as their encoded bytes.
/// </summary>
/// <remarks>
/// <list type="bullet">
/// <item>A decoded message keeps the fields it doesn't know, and encodes them as they are.</item>
/// <item>The fields are in the order of their tag numbers.</item>
/// <item>The bytes of a field aren't validated, since their type isn't known.</item>
/// </list>
/// </remarks>
public sealed class UnknownFields
    : IEquatable<UnknownFields>, IEnumerable<KeyValuePair<ushort, byte[]>>
{
    private readonly List<KeyValuePair<ushort, byte[]>> _fields;

    /// <summary>
    /// Creates a new empty unknown fields collection.
    /// </summary>
    public UnknownFields()
    {
        _fields = [];
    }

    /// <summary>
    /// Creates a new unknown fields collection from already sorted and unique fields.
    /// </summary>
    internal UnknownFields(List<KeyValuePair<ushort, byte[]>> sortedFields)
    {
        _fields = sortedFields;
    }

    /// <summary>
    /// Gets the number of fields.
    /// </summary>
    public int Count => _fields.Count;

    /// <summary>
    /// Gets the field at the <paramref name="index"/>, in the order of the tag numbers.
    /// </summary>
    public KeyValuePair<ushort, byte[]> this[int index] => _fields[index];

    /// <summary>
    /// Checks if there is a field with the <paramref name="tagNumber"/>.
    /// </summary>
    public bool Contains(ushort tagNumber)
    {
        return IndexOf(tagNumber) >= 0;
    }

    /// <summary>
    /// Gets the bytes of the field with the <paramref name="tagNumber"/>, if there is one.
    /// </summary>
    public bool TryGetValue(ushort tagNumber, [MaybeNullWhen(false)] out byte[] value)
    {
        int index = IndexOf(tagNumber);
        value = index >= 0 ? _fields[index].Value : null;
        return index >= 0;
    }

    /// <summary>
    /// Adds the field with the <paramref name="tagNumber"/> and the encoded value.
    /// </summary>
    /// <exception cref="ArgumentException">The tag number is 0, or is taken.</exception>
    public void Add(ushort tagNumber, byte[] value)
    {
        if (!TryAdd(tagNumber, value))
        {
            throw new ArgumentException(
                $"there is a field with the tag number {tagNumber}", nameof(tagNumber));
        }
    }

    /// <summary>
    /// Adds the field with the <paramref name="tagNumber"/> and the encoded value, if it is free.
    /// </summary>
    /// <returns><c>false</c> if there is a field with the tag number.</returns>
    /// <exception cref="ArgumentException">The tag number is 0.</exception>
    public bool TryAdd(ushort tagNumber, byte[] value)
    {
        ArgumentNullException.ThrowIfNull(value);
        if (tagNumber == 0)
        {
            throw new ArgumentException("a tag number is never 0", nameof(tagNumber));
        }
        if (_fields.Count == 0 || _fields[^1].Key < tagNumber)
        {
            _fields.Add(new KeyValuePair<ushort, byte[]>(tagNumber, value));
            return true;
        }
        int index = IndexOf(tagNumber);
        if (index >= 0)
        {
            return false;
        }
        _fields.Insert(~index, new KeyValuePair<ushort, byte[]>(tagNumber, value));
        return true;
    }

    /// <summary>
    /// Removes the field with the <paramref name="tagNumber"/>.
    /// </summary>
    /// <returns><c>false</c> if there is none.</returns>
    public bool Remove(ushort tagNumber)
    {
        int index = IndexOf(tagNumber);
        if (index < 0)
        {
            return false;
        }
        _fields.RemoveAt(index);
        return true;
    }

    /// <summary>
    /// Removes every field.
    /// </summary>
    public void Clear()
    {
        _fields.Clear();
    }

    /// <inheritdoc/>
    public bool Equals(UnknownFields? other)
    {
        if (other is null || other.Count != Count)
        {
            return false;
        }
        for (int index = 0; index < Count; index++)
        {
            if (_fields[index].Key != other._fields[index].Key
                || !_fields[index].Value.AsSpan().SequenceEqual(other._fields[index].Value))
            {
                return false;
            }
        }
        return true;
    }

    /// <inheritdoc/>
    public override bool Equals(object? obj)
    {
        return obj is UnknownFields other && Equals(other);
    }

    /// <inheritdoc/>
    public override int GetHashCode()
    {
        HashCode hash = default;
        foreach (KeyValuePair<ushort, byte[]> field in _fields)
        {
            hash.Add(field.Key);
            hash.AddBytes(field.Value);
        }
        return hash.ToHashCode();
    }

    /// <inheritdoc/>
    public IEnumerator<KeyValuePair<ushort, byte[]>> GetEnumerator()
    {
        return _fields.GetEnumerator();
    }

    /// <inheritdoc/>
    IEnumerator IEnumerable.GetEnumerator()
    {
        return GetEnumerator();
    }

    /// <summary>
    /// Gets the index of the field with the <paramref name="tagNumber"/>.
    /// </summary>
    /// <returns>The index, or the complement of where the field would go.</returns>
    private int IndexOf(ushort tagNumber)
    {
        int low = 0;
        int high = _fields.Count - 1;
        while (low <= high)
        {
            int middle = low + ((high - low) >> 1);
            ushort tag = _fields[middle].Key;
            if (tag == tagNumber)
            {
                return middle;
            }
            else if (tag < tagNumber)
            {
                low = middle + 1;
            }
            else
            {
                high = middle - 1;
            }
        }
        return ~low;
    }
}
