using System;

namespace ProtoPacket.Codecs;

/// <summary>
/// The binary encoding of the values of a type, without the decoding.
/// </summary>
/// <remarks>
/// <list type="bullet">
/// <item>A builder is an encoder of itself, so it encodes like the type it builds.</item>
/// <item>The <c>levels</c> are how many more structs, messages and variants can nest.</item>
/// </list>
/// </remarks>
/// <typeparam name="T">The type of the values.</typeparam>
public interface IEncoder<T>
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
    /// Writes the <paramref name="value"/>.
    /// </summary>
    /// <exception cref="PacketException">The value can't be encoded.</exception>
    static abstract void Write(ref PacketWriter writer, T value, int levels);

    /// <summary>
    /// Gets the bit of the <paramref name="value"/>, of a type whose values are bits.
    /// </summary>
    static virtual bool ToBit(T value)
    {
        throw new NotSupportedException("the values aren't bits");
    }
}
