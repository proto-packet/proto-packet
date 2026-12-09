using System;

namespace ProtoPacket.Codecs;

/// <summary>
/// The ref codec of an optional value whose ref is an <see cref="Option{T}"/>.
/// </summary>
/// <remarks>
/// <list type="bullet">
/// <item>An option of an option, and an optional key, are such values.</item>
/// <item>The encoding is that of an optional value. (see <see cref="OptionCodec{T, TCodec}"/>)</item>
/// </list>
/// </remarks>
public readonly struct OptionRefCodec<T, TRef, TCodec>
    : IRefCodecOf<Option<T>, Option<TRef>, OptionCodec<T, TCodec>>
    where TCodec : IRefCodec<T, TRef>
{
    /// <inheritdoc/>
    public static void Validate(ReadOnlySpan<byte> source, int levels)
    {
        Optionals.Validate<T, TRef, TCodec>(source, levels);
    }

    /// <inheritdoc/>
    public static Option<TRef> ReadRef(ReadOnlyMemory<byte> source)
    {
        return Optionals.ReadRef<T, TRef, TCodec>(source, out TRef value)
            ? new Option<TRef>(value)
            : default;
    }
}
