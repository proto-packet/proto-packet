using System;
using System.Text.Json;

namespace ProtoPacket.Codecs;

/// <summary>
/// The slot of a field of a struct or a message that is read from JSON.
/// </summary>
/// <remarks>
/// A field can only be set once.
/// </remarks>
public struct JsonField<T>
{
    private T _value;
    private bool _seen;

    /// <summary>
    /// Checks if the field is set.
    /// </summary>
    public bool IsSet { get; private set; }

    /// <summary>
    /// Gets the value, or the default value if the field isn't set.
    /// </summary>
    public readonly T Value => _value;

    /// <summary>
    /// Gets the value as a present option, or an absent one if the field isn't set.
    /// </summary>
    public readonly Option<T> Option => IsSet ? new Option<T>(_value) : default;

    /// <summary>
    /// Reads the value of the property of the field with the <paramref name="name"/>.
    /// </summary>
    /// <remarks>
    /// The reader is on the name of the property.
    /// </remarks>
    /// <exception cref="PacketException">The value isn't valid, or the field is set.</exception>
    public void Read<TCodec>(ref Utf8JsonReader reader, int levels, string name)
        where TCodec : ICodec<T>
    {
        JsonRead.Value(ref reader);
        Set(TCodec.ReadJson(ref reader, levels), name);
    }

    /// <summary>
    /// Reads the value of an optional field, which stays absent when the value is <c>null</c>.
    /// </summary>
    /// <remarks>
    /// The reader is on the name of the property.
    /// </remarks>
    /// <exception cref="PacketException">The value isn't valid, or the field is repeated.</exception>
    public void ReadOptional<TCodec>(ref Utf8JsonReader reader, int levels, string name)
        where TCodec : ICodec<T>
    {
        JsonRead.Value(ref reader);
        if (reader.TokenType == JsonTokenType.Null)
        {
            if (_seen)
            {
                throw JsonRead.Repeated($"field `{name}`");
            }
            _seen = true;
            return;
        }
        Set(TCodec.ReadJson(ref reader, levels), name);
    }

    /// <summary>
    /// Reads the base-64 text of the encoded value of the field with the <paramref name="name"/>.
    /// </summary>
    /// <remarks>
    /// The reader is on the value of the property.
    /// </remarks>
    /// <exception cref="PacketException">The value isn't valid, or the field is set.</exception>
    public void ReadEncoded<TCodec>(ref Utf8JsonReader reader, int levels, string name)
        where TCodec : ICodec<T>
    {
        Set(JsonRead.Encoded<T, TCodec>(ref reader, levels), name);
    }

    /// <summary>
    /// Sets the <paramref name="value"/> of the field with the <paramref name="name"/>.
    /// </summary>
    /// <exception cref="PacketException">The field is repeated.</exception>
    public void Set(T value, string name)
    {
        if (_seen)
        {
            throw JsonRead.Repeated($"field `{name}`");
        }
        _value = value;
        _seen = true;
        IsSet = true;
    }

    /// <summary>
    /// Gets the value of the required field with the <paramref name="name"/>.
    /// </summary>
    /// <exception cref="PacketException">The field isn't set.</exception>
    public readonly T Required(string name)
    {
        return IsSet ? _value : throw JsonRead.Missing(name);
    }
}
