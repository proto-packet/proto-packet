using System;
using System.Collections;
using System.Collections.Generic;
using ProtoPacket.Codecs;

namespace ProtoPacket;

/// <summary>
/// The fields of an encoded message that its type doesn't know, by tag number.
/// </summary>
/// <remarks>
/// The fields are found in the bytes of the message, which aren't copied.
/// </remarks>
public readonly struct UnknownFieldsRef : IReadOnlyCollection<KeyValuePair<ushort, ReadOnlyMemory<byte>>>
{
    private readonly ReadOnlyMemory<byte> _message;
    private readonly ushort[]? _knownTags;

    /// <summary>
    /// Creates a new ref of the fields of the valid <paramref name="message"/> without the <paramref name="knownTags"/>.
    /// </summary>
    /// <remarks>
    /// The known tags are in increasing order.
    /// </remarks>
    public UnknownFieldsRef(ReadOnlyMemory<byte> message, ushort[] knownTags)
    {
        _message = message;
        _knownTags = knownTags;
    }

    /// <summary>
    /// Gets the number of unknown fields.
    /// </summary>
    public int Count
    {
        get
        {
            int count = 0;
            foreach (KeyValuePair<ushort, ReadOnlyMemory<byte>> entry in EncodedMessages.All(_message))
            {
                count += IsKnown(entry.Key) ? 0 : 1;
            }
            return count;
        }
    }

    /// <summary>
    /// Checks if there is an unknown field with the <paramref name="tagNumber"/>.
    /// </summary>
    public bool Contains(ushort tagNumber)
    {
        return TryGetValue(tagNumber, out _);
    }

    /// <summary>
    /// Gets the encoded value of the unknown field with the <paramref name="tagNumber"/>.
    /// </summary>
    /// <returns><c>false</c> if there is no such field.</returns>
    public bool TryGetValue(ushort tagNumber, out ReadOnlyMemory<byte> value)
    {
        value = default;
        return !IsKnown(tagNumber) && EncodedMessages.TryGet(_message, tagNumber, out value);
    }

    /// <summary>
    /// Gets an enumerator of the unknown fields, in the order of their tag numbers.
    /// </summary>
    public IEnumerator<KeyValuePair<ushort, ReadOnlyMemory<byte>>> GetEnumerator()
    {
        foreach (KeyValuePair<ushort, ReadOnlyMemory<byte>> field in EncodedMessages.All(_message))
        {
            if (!IsKnown(field.Key))
            {
                yield return field;
            }
        }
    }

    /// <inheritdoc/>
    IEnumerator IEnumerable.GetEnumerator()
    {
        return GetEnumerator();
    }

    /// <summary>
    /// Checks if the <paramref name="tagNumber"/> is of a field the type knows.
    /// </summary>
    private bool IsKnown(ushort tagNumber)
    {
        return _knownTags is not null && Array.BinarySearch(_knownTags, tagNumber) >= 0;
    }
}
