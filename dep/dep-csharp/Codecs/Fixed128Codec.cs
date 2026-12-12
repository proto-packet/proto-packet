using System;
using System.Buffers.Binary;
using System.Text;
using System.Text.Json;

namespace ProtoPacket.Codecs;

/// <summary>
/// The codec of a <c>fixed&lt;P, S&gt;</c> of more than 18 digits, which is its scaled little-endian <c>i128</c>.
/// </summary>
/// <remarks>
/// <list type="bullet">
/// <item>A reader takes no scaled integer of more than <c>P</c> digits.</item>
/// <item>In JSON, a value is its text with <c>S</c> digits after the point. (ex: <c>"12.50"</c>)</item>
/// <item>Text with fewer digits after the point is read too, and so is an integer number.</item>
/// </list>
/// </remarks>
/// <typeparam name="TPrecision">The digit type of the precision <c>P</c>.</typeparam>
/// <typeparam name="TScale">The digit type of the scale <c>S</c>.</typeparam>
public readonly struct Fixed128Codec<TPrecision, TScale> : ICodec<Fixed128<TPrecision, TScale>>
    where TPrecision : IArrayLength
    where TScale : IArrayLength
{
    /// <inheritdoc/>
    public static int Size => 16;

    /// <inheritdoc/>
    public static bool IsTextKey => true;

    /// <inheritdoc/>
    public static void Write(ref PacketWriter writer, Fixed128<TPrecision, TScale> value, int levels)
    {
        writer.WriteU128((UInt128)value.Scaled);
    }

    /// <inheritdoc/>
    public static Fixed128<TPrecision, TScale> Read(ReadOnlySpan<byte> source, int levels)
    {
        Check.Exact(source, 16);
        Int128 scaled = BinaryPrimitives.ReadInt128LittleEndian(source);
        if (!Fixed128<TPrecision, TScale>.IsValidScaled(scaled))
        {
            throw new PacketException(PacketError.InvalidFixed);
        }
        return Fixed128<TPrecision, TScale>.FromScaled(scaled);
    }

    /// <inheritdoc/>
    public static int Compare(Fixed128<TPrecision, TScale> x, Fixed128<TPrecision, TScale> y)
    {
        return x.CompareTo(y);
    }

    /// <inheritdoc/>
    public static bool AreEqual(Fixed128<TPrecision, TScale> x, Fixed128<TPrecision, TScale> y)
    {
        return x == y;
    }

    /// <inheritdoc/>
    public static int Hash(Fixed128<TPrecision, TScale> value)
    {
        return value.GetHashCode();
    }

    /// <inheritdoc/>
    public static void WriteJson(JsonWriter writer, Fixed128<TPrecision, TScale> value, int levels)
    {
        writer.Text(value.ToString());
    }

    /// <inheritdoc/>
    public static Fixed128<TPrecision, TScale> ReadJson(ref Utf8JsonReader reader, int levels)
    {
        return Parse(JsonRead.NumberText(ref reader));
    }

    /// <inheritdoc/>
    public static void WriteKey(JsonWriter writer, Fixed128<TPrecision, TScale> value)
    {
        writer.NameText(value.ToString());
    }

    /// <inheritdoc/>
    public static Fixed128<TPrecision, TScale> ReadKey(ReadOnlySpan<byte> key)
    {
        return Parse(Encoding.UTF8.GetString(key));
    }

    /// <summary>
    /// Parses the <paramref name="text"/> of a value.
    /// </summary>
    private static Fixed128<TPrecision, TScale> Parse(string text)
    {
        return Fixed128<TPrecision, TScale>.TryParse(text, out Fixed128<TPrecision, TScale> value)
            ? value
            : throw PacketException.Json(
                $"expected the text of a fixed<{TPrecision.Length}, {TScale.Length}>");
    }
}
