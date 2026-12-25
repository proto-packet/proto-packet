using System;
using System.Globalization;
using System.Numerics;
using System.Text;
using System.Text.Json;

namespace ProtoPacket.Codecs;

/// <summary>
/// The codec of a <c>bigint</c>, which is its fewest little-endian two's complement bytes.
/// </summary>
/// <remarks>
/// <list type="bullet">
/// <item>0 is no bytes, and a reader takes no more bytes than the fewest.</item>
/// <item>In JSON, a value is its decimal text, and an integer number is read too. (ex: <c>"-129"</c>)</item>
/// <item>A value of more than 4,300 digits has no JSON.</item>
/// </list>
/// </remarks>
public readonly struct BigIntCodec : ICodec<BigInteger>
{
    /// <summary>
    /// The most digits of a value in JSON.
    /// </summary>
    /// <remarks>
    /// A longer one takes so long to convert that it blocks a server.
    /// </remarks>
    private const int MaxDigits = 4300;

    /// <summary>
    /// The first integer with more than <see cref="MaxDigits"/> digits.
    /// </summary>
    private static readonly BigInteger Limit = BigInteger.Pow(10, MaxDigits);

    /// <inheritdoc/>
    public static int Size => Codec.VariableSize;

    /// <inheritdoc/>
    public static bool IsTextKey => true;

    /// <inheritdoc/>
    public static void Write(ref PacketWriter writer, BigInteger value, int levels)
    {
        if (!value.IsZero)
        {
            value.TryWriteBytes(writer.Reserve(value.GetByteCount()), out _);
        }
    }

    /// <inheritdoc/>
    public static BigInteger Read(ReadOnlySpan<byte> source, int levels)
    {
        if (source.IsEmpty)
        {
            return BigInteger.Zero;
        }
        byte last = source[^1];
        bool isSignByte = last switch
        {
            0x00 => source.Length == 1 || (source[^2] & 0x80) == 0,
            0xFF => source.Length > 1 && (source[^2] & 0x80) != 0,
            _ => false,
        };
        if (isSignByte)
        {
            throw new PacketException(PacketError.InvalidBigInt);
        }
        return new BigInteger(source);
    }

    /// <inheritdoc/>
    public static int Compare(BigInteger x, BigInteger y)
    {
        return x.CompareTo(y);
    }

    /// <inheritdoc/>
    public static bool AreEqual(BigInteger x, BigInteger y)
    {
        return x == y;
    }

    /// <inheritdoc/>
    public static int Hash(BigInteger value)
    {
        return value.GetHashCode();
    }

    /// <inheritdoc/>
    public static void WriteJson(JsonWriter writer, BigInteger value, int levels)
    {
        writer.Text(Text(value));
    }

    /// <inheritdoc/>
    public static BigInteger ReadJson(ref Utf8JsonReader reader, int levels)
    {
        return Parse(JsonRead.NumberText(ref reader));
    }

    /// <inheritdoc/>
    public static void WriteKey(JsonWriter writer, BigInteger value)
    {
        writer.NameText(Text(value));
    }

    /// <inheritdoc/>
    public static BigInteger ReadKey(ReadOnlySpan<byte> key)
    {
        return Parse(Encoding.UTF8.GetString(key));
    }

    /// <summary>
    /// Gets the decimal text of the <paramref name="value"/>.
    /// </summary>
    private static string Text(BigInteger value)
    {
        if (BigInteger.Abs(value) >= Limit)
        {
            throw new PacketException(PacketError.TooLarge);
        }
        return value.ToString(CultureInfo.InvariantCulture);
    }

    /// <summary>
    /// Parses the decimal <paramref name="text"/> of an integer, which is an optional <c>-</c> and digits.
    /// </summary>
    private static BigInteger Parse(string text)
    {
        bool isNegative = text.StartsWith('-');
        ReadOnlySpan<char> digits = isNegative ? text.AsSpan(1) : text.AsSpan();
        if (digits.IsEmpty || digits.ContainsAnyExceptInRange('0', '9'))
        {
            throw PacketException.Json("expected the decimal text of an integer");
        }
        ReadOnlySpan<char> significant = digits.TrimStart('0');
        if (significant.IsEmpty)
        {
            return BigInteger.Zero;
        }
        if (significant.Length > MaxDigits)
        {
            throw PacketException.Json($"expected an integer of at most {MaxDigits} digits");
        }
        BigInteger magnitude = BigInteger.Parse(
            significant, NumberStyles.None, CultureInfo.InvariantCulture);
        return isNegative ? BigInteger.Negate(magnitude) : magnitude;
    }
}
