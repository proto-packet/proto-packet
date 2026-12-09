using System;

namespace ProtoPacket.Codecs;

/// <summary>
/// The ref codec of an optional <c>string</c>, whose ref is the decoded string.
/// </summary>
/// <remarks>
/// The ref of an absent value is <c>null</c>. (see <see cref="NullableCodec{T, TCodec}"/>)
/// </remarks>
public readonly struct NullableStringRefCodec
    : IRefCodecOf<string?, string?, NullableCodec<string, StringCodec>>
{
    /// <inheritdoc/>
    public static void Validate(ReadOnlySpan<byte> source, int levels)
    {
        Optionals.Validate<string, string, StringCodec>(source, levels);
    }

    /// <inheritdoc/>
    public static string? ReadRef(ReadOnlyMemory<byte> source)
    {
        return Optionals.ReadRef<string, string, StringCodec>(source, out string value)
            ? value
            : null;
    }
}
