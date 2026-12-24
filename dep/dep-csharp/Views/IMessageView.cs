using System;

namespace ProtoPacket;

/// <summary>
/// The read access to the fields of any message by their tag numbers.
/// </summary>
/// <remarks>
/// The native value, the ref and the buffer of every message have it.
/// </remarks>
public interface IMessageView
{
    /// <summary>
    /// Gets the field with the <paramref name="tagNumber"/>, or <c>null</c> if it is absent.
    /// </summary>
    /// <remarks>
    /// <list type="bullet">
    /// <item>A field that the type knows is the value its property gets.</item>
    /// <item>A field of a buffer is the value its ref gets.</item>
    /// <item>A present field of an optional type is an <see cref="Option{T}"/>, even without a value.</item>
    /// <item>A field that the type doesn't know is its encoded bytes.</item>
    /// <item>The bytes are a <c>byte[]</c> of a native value, or a <see cref="ReadOnlyMemory{T}"/> of a ref or a buffer.</item>
    /// </list>
    /// </remarks>
    object? GetField(ushort tagNumber);
}
