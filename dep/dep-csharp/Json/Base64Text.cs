using System;

namespace ProtoPacket.Codecs;

/// <summary>
/// The base-64 text of bytes, with <c>+</c>, <c>/</c> and its <c>=</c> padding.
/// </summary>
/// <remarks>
/// A reader takes only the one text of some bytes: padded, with 0 bits after the last byte.
/// </remarks>
public static class Base64Text
{
    /// <summary>
    /// Gets the decoded byte length of the UTF-8 base-64 <paramref name="text"/>, or -1 if its length or padding is invalid.
    /// </summary>
    public static int DecodedLength(ReadOnlySpan<byte> text)
    {
        if (text.Length % 4 != 0)
        {
            return -1;
        }
        if (text.IsEmpty)
        {
            return 0;
        }
        int padding = text.EndsWith("=="u8) ? 2 : text.EndsWith("="u8) ? 1 : 0;
        return text.Length / 4 * 3 - padding;
    }

    /// <summary>
    /// Decodes the UTF-8 base-64 <paramref name="text"/>, or returns <c>null</c> if it is invalid.
    /// </summary>
    public static byte[]? Decode(ReadOnlySpan<byte> text)
    {
        int decodedLength = DecodedLength(text);
        if (decodedLength < 0)
        {
            return null;
        }
        int padding = text.EndsWith("=="u8) ? 2 : text.EndsWith("="u8) ? 1 : 0;
        byte[] bytes = new byte[decodedLength];
        int target = 0;
        for (int start = 0; start < text.Length; start += 4)
        {
            bool isLast = start + 4 == text.Length;
            int sextets = isLast ? 4 - padding : 4;
            int value = 0;
            for (int index = 0; index < sextets; index++)
            {
                int sextet = Sextet(text[start + index]);
                if (sextet < 0)
                {
                    return null;
                }
                value = (value << 6) | sextet;
            }
            value <<= 6 * (4 - sextets);
            int count = sextets - 1;
            if ((value & (0xFFFFFF >> (8 * count))) != 0)
            {
                return null;
            }
            for (int index = 0; index < count; index++)
            {
                bytes[target++] = (byte)(value >> (16 - 8 * index));
            }
        }
        return bytes;
    }

    /// <summary>
    /// Gets the 6 bits of the base-64 character <paramref name="c"/>, or -1 if it isn't one.
    /// </summary>
    private static int Sextet(byte c)
    {
        return c switch
        {
            >= (byte)'A' and <= (byte)'Z' => c - 'A',
            >= (byte)'a' and <= (byte)'z' => c - 'a' + 26,
            >= (byte)'0' and <= (byte)'9' => c - '0' + 52,
            (byte)'+' => 62,
            (byte)'/' => 63,
            _ => -1,
        };
    }
}
