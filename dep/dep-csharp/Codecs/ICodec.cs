using System;
using System.Text.Json;

namespace ProtoPacket.Codecs;

/// <summary>
/// The binary and JSON forms of the values of a type, and their order.
/// </summary>
/// <remarks>
/// <list type="bullet">
/// <item>A codec is a struct of static members, so generic code is specialized for it.</item>
/// <item>The <c>levels</c> are how many more structs, messages and variants can nest.</item>
/// </list>
/// </remarks>
/// <typeparam name="T">The type of the values.</typeparam>
public interface ICodec<T>
{
    /// <summary>
    /// Gets the size of every encoded value, or <see cref="Codec.VariableSize"/>.
    /// </summary>
    static abstract int Size { get; }

    /// <summary>
    /// Checks if a value is a bit in a struct, an array, a list and a map, as a <c>bool</c> is.
    /// </summary>
    static virtual bool IsBit => false;

    /// <summary>
    /// Checks if no value is zeros or no bytes, so an optional value has no presence byte.
    /// </summary>
    /// <remarks>
    /// An enum and a variant are never zero.
    /// </remarks>
    static virtual bool IsNeverZero => false;

    /// <summary>
    /// Checks if the bytes of the values are in the memory of a value, on this machine.
    /// </summary>
    /// <remarks>
    /// The values of a list of such a type are copied at once.
    /// </remarks>
    static virtual bool IsPlain => false;

    /// <summary>
    /// Checks if a value is a key of a JSON object, so a map of the keys is an object.
    /// </summary>
    static virtual bool IsTextKey => false;

    /// <summary>
    /// Writes the <paramref name="value"/>.
    /// </summary>
    /// <exception cref="PacketException">The value can't be encoded.</exception>
    static abstract void Write(ref PacketWriter writer, T value, int levels);

    /// <summary>
    /// Reads a value from all of the <paramref name="source"/>.
    /// </summary>
    /// <exception cref="PacketException">The bytes aren't the one encoding of a value.</exception>
    static abstract T Read(ReadOnlySpan<byte> source, int levels);

    /// <summary>
    /// Compares the values in the order of the format.
    /// </summary>
    static abstract int Compare(T x, T y);

    /// <summary>
    /// Checks if the values are equal.
    /// </summary>
    static abstract bool AreEqual(T x, T y);

    /// <summary>
    /// Gets the hash code of the <paramref name="value"/>.
    /// </summary>
    static abstract int Hash(T value);

    /// <summary>
    /// Writes the JSON text of the <paramref name="value"/>.
    /// </summary>
    /// <exception cref="PacketException">The value can't be written.</exception>
    static abstract void WriteJson(JsonWriter writer, T value, int levels);

    /// <summary>
    /// Reads a value from the current JSON token, and leaves the reader on its last token.
    /// </summary>
    /// <exception cref="PacketException">The JSON text isn't a value.</exception>
    static abstract T ReadJson(ref Utf8JsonReader reader, int levels);

    /// <summary>
    /// Gets the bit of the <paramref name="value"/>, of a type whose values are bits.
    /// </summary>
    static virtual bool ToBit(T value)
    {
        throw new NotSupportedException("the values aren't bits");
    }

    /// <summary>
    /// Gets the value of the <paramref name="bit"/>, of a type whose values are bits.
    /// </summary>
    static virtual T FromBit(bool bit)
    {
        throw new NotSupportedException("the values aren't bits");
    }

    /// <summary>
    /// Writes the <paramref name="value"/> as a property name, when the values are text keys.
    /// </summary>
    static virtual void WriteKey(JsonWriter writer, T value)
    {
        throw new NotSupportedException("the values aren't text keys");
    }

    /// <summary>
    /// Reads a value from a UTF-8 property name, when the values are text keys.
    /// </summary>
    /// <exception cref="PacketException">The key isn't a value.</exception>
    static virtual T ReadKey(ReadOnlySpan<byte> key)
    {
        throw new NotSupportedException("the values aren't text keys");
    }
}
