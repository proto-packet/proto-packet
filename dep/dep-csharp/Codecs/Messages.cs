using System;
using System.Collections.Generic;

namespace ProtoPacket.Codecs;

/// <summary>
/// The parts of the codecs of messages that their fields don't change.
/// </summary>
public static class Messages
{
    /// <summary>
    /// Adds the unknown field with the <paramref name="tag"/> and the encoded value.
    /// </summary>
    /// <remarks>
    /// The tags of a valid message are strictly increasing, so the field isn't repeated.
    /// </remarks>
    public static void AddUnknown(
        ref UnknownFields? unknownFields, ushort tag, ReadOnlySpan<byte> value)
    {
        unknownFields ??= new UnknownFields();
        unknownFields.Add(tag, value.ToArray());
    }

    /// <summary>
    /// Gets the bytes of the unknown field with the <paramref name="tag"/>, or <c>null</c> if there is none.
    /// </summary>
    public static byte[]? GetUnknown(UnknownFields? unknownFields, ushort tag)
    {
        return unknownFields is not null && unknownFields.TryGetValue(tag, out byte[]? value) ? value : null;
    }

    /// <summary>
    /// Checks if the unknown fields are equal, where <c>null</c> is no fields.
    /// </summary>
    public static bool AreEqual(UnknownFields? x, UnknownFields? y)
    {
        if (x is null || x.Count == 0)
        {
            return y is null || y.Count == 0;
        }
        return x.Equals(y);
    }

    /// <summary>
    /// Gets the hash code of the unknown fields, where <c>null</c> is no fields.
    /// </summary>
    public static int Hash(UnknownFields? unknownFields)
    {
        return unknownFields is null || unknownFields.Count == 0 ? 0 : unknownFields.GetHashCode();
    }

    /// <summary>
    /// Writes a JSON property for each unknown field, of its tag number and its base-64 bytes.
    /// </summary>
    public static void WriteJson(JsonWriter writer, UnknownFields? unknownFields)
    {
        if (unknownFields is null)
        {
            return;
        }
        foreach (KeyValuePair<ushort, byte[]> field in unknownFields)
        {
            writer.NameNumber(field.Key);
            writer.Base64(field.Value);
        }
    }
}
