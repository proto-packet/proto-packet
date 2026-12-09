using System;

namespace ProtoPacket.Codecs;

/// <summary>
/// A codec that also reads a value as a ref of its bytes, which is read when it is used.
/// </summary>
/// <remarks>
/// <list type="bullet">
/// <item>The bytes are validated once, and accepted when the codec reads a value from them.</item>
/// <item>A ref reads valid bytes, so it doesn't check them again.</item>
/// <item>A number, an enum or a time is its own ref. (see <see cref="DecodedRefCodec{T, TCodec}"/>)</item>
/// </list>
/// </remarks>
/// <typeparam name="T">The type of the values.</typeparam>
/// <typeparam name="TRef">The type of the refs.</typeparam>
public interface IRefCodec<T, TRef> : ICodec<T>
{
    /// <summary>
    /// Validates all of the <paramref name="source"/>, which is valid when a value can be read from it.
    /// </summary>
    /// <exception cref="PacketException">The bytes aren't the one encoding of a value.</exception>
    static abstract void Validate(ReadOnlySpan<byte> source, int levels);

    /// <summary>
    /// Reads the ref of the valid <paramref name="source"/>.
    /// </summary>
    static abstract TRef ReadRef(ReadOnlyMemory<byte> source);

    /// <summary>
    /// Gets the ref of the <paramref name="bit"/>, of a type whose values are bits.
    /// </summary>
    static virtual TRef ReadRefBit(bool bit)
    {
        throw new NotSupportedException("the values aren't bits");
    }
}
