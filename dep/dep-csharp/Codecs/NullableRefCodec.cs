using System;

namespace ProtoPacket.Codecs;

/// <summary>
/// The ref codec of an optional value of a reference type, whose ref is a struct.
/// </summary>
/// <remarks>
/// The ref of an absent value is <c>null</c>. (see <see cref="NullableCodec{T, TCodec}"/>)
/// </remarks>
public readonly struct NullableRefCodec<T, TRef, TCodec>
    : IRefCodecOf<T?, TRef?, NullableCodec<T, TCodec>>
    where T : class
    where TRef : struct
    where TCodec : IRefCodec<T, TRef>
{
    /// <inheritdoc/>
    public static void Validate(ReadOnlySpan<byte> source, int levels)
    {
        Optionals.Validate<T, TRef, TCodec>(source, levels);
    }

    /// <inheritdoc/>
    public static TRef? ReadRef(ReadOnlyMemory<byte> source)
    {
        return Optionals.ReadRef<T, TRef, TCodec>(source, out TRef value) ? value : null;
    }
}
