using System;
using System.Collections.Generic;
using System.Globalization;
using System.Text;
using System.Text.Json;

namespace ProtoPacket.Codecs;

/// <summary>
/// The reads of JSON tokens, for the codecs.
/// </summary>
/// <remarks>
/// <list type="bullet">
/// <item>A read of a value starts on its first token, and ends on its last.</item>
/// <item>An integer that a reader could take as a float is text, and is read from either.</item>
/// </list>
/// </remarks>
public static class JsonRead
{
    /// <summary>
    /// The maximum JSON container nesting depth accepted while parsing.
    /// </summary>
    public const int MaxDepth = 128;

    /// <summary>
    /// Gets the options of a reader of a value.
    /// </summary>
    public static JsonReaderOptions Options => new JsonReaderOptions { MaxDepth = MaxDepth };

    /// <summary>
    /// Creates the exception of a token that isn't the <paramref name="expected"/> one.
    /// </summary>
    public static PacketException Unexpected(ref Utf8JsonReader reader, string expected)
    {
        return PacketException.Json($"expected {expected}, got {reader.TokenType}");
    }

    /// <summary>
    /// Moves to the value of a property, from its name.
    /// </summary>
    /// <remarks>
    /// A string or a name with an escape is checked to be valid UTF-16, so a comparison with it can't throw.
    /// </remarks>
    /// <exception cref="PacketException">The string has a surrogate that isn't in a pair.</exception>
    public static void Value(ref Utf8JsonReader reader)
    {
        if (!reader.Read())
        {
            throw PacketException.Json("expected a value");
        }
        if (IsText(reader.TokenType) && reader.ValueIsEscaped)
        {
            _ = Text(ref reader);
        }
    }

    /// <summary>
    /// Checks the token is the start of an object.
    /// </summary>
    public static void StartObject(ref Utf8JsonReader reader)
    {
        if (reader.TokenType != JsonTokenType.StartObject)
        {
            throw Unexpected(ref reader, "an object");
        }
    }

    /// <summary>
    /// Checks the token is the start of an array.
    /// </summary>
    public static void StartArray(ref Utf8JsonReader reader)
    {
        if (reader.TokenType != JsonTokenType.StartArray)
        {
            throw Unexpected(ref reader, "an array");
        }
    }

    /// <summary>
    /// Moves to the name of the next property of an object.
    /// </summary>
    /// <returns><c>false</c> at the end of the object.</returns>
    public static bool NextProperty(ref Utf8JsonReader reader)
    {
        Value(ref reader);
        return reader.TokenType == JsonTokenType.PropertyName;
    }

    /// <summary>
    /// Moves to the next element of an array. Returns <c>false</c> at the end of the array.
    /// </summary>
    public static bool NextElement(ref Utf8JsonReader reader)
    {
        Value(ref reader);
        return reader.TokenType != JsonTokenType.EndArray;
    }

    /// <summary>
    /// Reads the next field of a struct that is an array of its fields, with the codec of the whole field.
    /// </summary>
    /// <exception cref="PacketException">The value isn't valid, or the array is at its end.</exception>
    public static T Field<T, TCodec>(ref Utf8JsonReader reader, int levels)
        where TCodec : ICodec<T>
    {
        if (!NextElement(ref reader))
        {
            throw PacketException.Json("an array has fewer values than the struct has fields");
        }
        return TCodec.ReadJson(ref reader, levels);
    }

    /// <summary>
    /// Moves to the end of a struct that is an array of its fields.
    /// </summary>
    /// <exception cref="PacketException">The array has another value.</exception>
    public static void EndFields(ref Utf8JsonReader reader)
    {
        if (NextElement(ref reader))
        {
            throw PacketException.Json("an array has more values than the struct has fields");
        }
    }

    /// <summary>
    /// Checks the token is <c>null</c>.
    /// </summary>
    public static void Null(ref Utf8JsonReader reader)
    {
        if (reader.TokenType != JsonTokenType.Null)
        {
            throw Unexpected(ref reader, "null");
        }
    }

    /// <summary>
    /// Skips the value of a property, from its name.
    /// </summary>
    public static void Skip(ref Utf8JsonReader reader)
    {
        reader.Skip();
    }

    /// <summary>
    /// Reads the text of a string, or of the name of a property.
    /// </summary>
    public static string Text(ref Utf8JsonReader reader)
    {
        if (!IsText(reader.TokenType))
        {
            throw Unexpected(ref reader, "a string");
        }
        try
        {
            return reader.GetString() ?? string.Empty;
        }
        catch (InvalidOperationException exception)
        {
            throw new PacketException(
                PacketError.InvalidJson, "a string isn't valid UTF-16", exception);
        }
    }

    /// <summary>
    /// Reads the UTF-8 bytes of a string, or of the name of a property, without its escapes.
    /// </summary>
    public static ReadOnlySpan<byte> Utf8(ref Utf8JsonReader reader)
    {
        if (!IsText(reader.TokenType))
        {
            throw Unexpected(ref reader, "a string");
        }
        if (!reader.ValueIsEscaped && !reader.HasValueSequence)
        {
            return reader.ValueSpan;
        }
        return Encoding.UTF8.GetBytes(Text(ref reader));
    }

    /// <summary>
    /// Reads a <c>bool</c>.
    /// </summary>
    public static bool Bool(ref Utf8JsonReader reader)
    {
        return reader.TokenType switch
        {
            JsonTokenType.True => true,
            JsonTokenType.False => false,
            _ => throw Unexpected(ref reader, "a bool"),
        };
    }

    /// <summary>
    /// Reads an integer number, which isn't text.
    /// </summary>
    public static Int128 SmallInteger(ref Utf8JsonReader reader, Int128 min, Int128 max)
    {
        if (reader.TokenType != JsonTokenType.Number)
        {
            throw Unexpected(ref reader, "an integer");
        }
        return InRange(NumberToken(ref reader), min, max);
    }

    /// <summary>
    /// Reads an integer from its text or its number.
    /// </summary>
    /// <remarks>
    /// <list type="bullet">
    /// <item>The text is digits after an optional <c>-</c> for signed types.</item>
    /// <item>The number is within a <c>u64</c> or an <c>i64</c>, as Rust reads it.</item>
    /// </list>
    /// </remarks>
    public static Int128 LargeInteger(ref Utf8JsonReader reader, Int128 min, Int128 max)
    {
        return reader.TokenType switch
        {
            JsonTokenType.Number => InRange(NumberToken(ref reader), min, max),
            JsonTokenType.String => InRange(ParseInteger(Utf8(ref reader), min < 0), min, max),
            _ => throw Unexpected(ref reader, "an integer"),
        };
    }

    /// <summary>
    /// Reads a <c>u128</c> from its text or its number.
    /// </summary>
    public static UInt128 U128(ref Utf8JsonReader reader)
    {
        if (reader.TokenType == JsonTokenType.String)
        {
            Integer integer = ParseInteger(Utf8(ref reader), false);
            return integer.Magnitude;
        }
        return (UInt128)LargeInteger(ref reader, 0, ulong.MaxValue);
    }

    /// <summary>
    /// Parses the JSON integer of a text key, of a type whose values are numbers. (ex: <c>"7"</c>)
    /// </summary>
    public static Int128 SmallIntegerKey(ReadOnlySpan<byte> key, Int128 min, Int128 max)
    {
        ReadOnlySpan<byte> digits = !key.IsEmpty && key[0] == (byte)'-' ? key[1..] : key;
        bool isJson = !digits.IsEmpty
            && char.IsAsciiDigit((char)digits[0])
            && (digits[0] != (byte)'0' || digits.Length == 1);
        if (!isJson || key.SequenceEqual("-0"u8) || !IsWithin64Bits(key))
        {
            throw PacketException.Json("expected an integer key");
        }
        return InRange(ParseInteger(key, true), min, max);
    }

    /// <summary>
    /// Parses the integer of a text key, of a type whose values are text. (ex: <c>"7"</c>)
    /// </summary>
    public static Int128 IntegerKey(ReadOnlySpan<byte> key, Int128 min, Int128 max)
    {
        return InRange(ParseInteger(key, min < 0), min, max);
    }

    /// <summary>
    /// Parses the <c>u128</c> of a text key.
    /// </summary>
    public static UInt128 U128Key(ReadOnlySpan<byte> key)
    {
        return ParseInteger(key, false).Magnitude;
    }

    /// <summary>
    /// Reads an <c>f64</c>, from its number or the text of its name. (ex: <c>"NaN"</c>)
    /// </summary>
    public static double F64(ref Utf8JsonReader reader)
    {
        if (reader.TokenType == JsonTokenType.String)
        {
            return NonFinite(Utf8(ref reader));
        }
        if (reader.TokenType != JsonTokenType.Number)
        {
            throw Unexpected(ref reader, "a number");
        }
        double value = double.Parse(
            reader.ValueSpan, NumberStyles.Float, CultureInfo.InvariantCulture);
        if (!double.IsFinite(value))
        {
            throw PacketException.Json("a number is out of range");
        }
        return value;
    }

    /// <summary>
    /// Reads an <c>f32</c>, from its number or the text of its name. (ex: <c>"NaN"</c>)
    /// </summary>
    /// <remarks>
    /// <list type="bullet">
    /// <item>An integer of a <c>u64</c> or an <c>i64</c> is rounded to the <c>f32</c> once.</item>
    /// <item>Any other number is rounded to an <c>f64</c>, and then to the <c>f32</c>.</item>
    /// </list>
    /// </remarks>
    public static float F32(ref Utf8JsonReader reader)
    {
        if (reader.TokenType == JsonTokenType.String)
        {
            return (float)NonFinite(Utf8(ref reader));
        }
        double wide = F64(ref reader);
        ReadOnlySpan<byte> token = reader.ValueSpan;
        float value = IsInteger(token) && IsWithin64Bits(token)
            ? float.Parse(token, NumberStyles.Float, CultureInfo.InvariantCulture)
            : (float)wide;
        if (!float.IsFinite(value))
        {
            throw PacketException.Json("a number is too large for an f32");
        }
        return value;
    }

    /// <summary>
    /// Reads the number of a probability, from 0 to 1.
    /// </summary>
    public static double Probability(ref Utf8JsonReader reader)
    {
        if (reader.TokenType != JsonTokenType.Number)
        {
            throw Unexpected(ref reader, "a number from 0 to 1");
        }
        double value = double.Parse(
            reader.ValueSpan, NumberStyles.Float, CultureInfo.InvariantCulture);
        if (!(value >= 0 && value <= 1))
        {
            throw PacketException.Json("a probability isn't from 0 to 1");
        }
        return value;
    }

    /// <summary>
    /// Reads the decimal text of a number, from a string or an integer number. (ex: <c>-7</c>)
    /// </summary>
    /// <remarks>
    /// The integer number is within a <c>u64</c> or an <c>i64</c>, as Rust reads it.
    /// </remarks>
    public static string NumberText(ref Utf8JsonReader reader)
    {
        return reader.TokenType switch
        {
            JsonTokenType.String => Text(ref reader),
            JsonTokenType.Number => NumberToken(ref reader).ToString(),
            _ => throw Unexpected(ref reader, "the text of a number"),
        };
    }

    /// <summary>
    /// Reads the tag number of the name of a property, or 0 if it isn't one.
    /// </summary>
    /// <remarks>
    /// <list type="bullet">
    /// <item>A tag number is from 1 to 65,535, with no leading zeros.</item>
    /// <item>A name starts with a letter, so it is never a tag number.</item>
    /// </list>
    /// </remarks>
    public static ushort Tag(ref Utf8JsonReader reader)
    {
        return Tag(Utf8(ref reader));
    }

    /// <summary>
    /// Gets the tag number of the <paramref name="key"/>, or 0 if it isn't one.
    /// </summary>
    public static ushort Tag(ReadOnlySpan<byte> key)
    {
        if (key.IsEmpty || key.Length > 5 || key[0] == (byte)'0')
        {
            return 0;
        }
        int value = 0;
        foreach (byte c in key)
        {
            if (c < (byte)'0' || c > (byte)'9')
            {
                return 0;
            }
            value = value * 10 + (c - '0');
        }
        return value <= ushort.MaxValue ? (ushort)value : (ushort)0;
    }

    /// <summary>
    /// Reads the bytes of base-64 text.
    /// </summary>
    public static byte[] Bytes(ref Utf8JsonReader reader)
    {
        if (reader.TokenType != JsonTokenType.String)
        {
            throw Unexpected(ref reader, "base-64 text");
        }
        return Base64Text.Decode(Utf8(ref reader))
            ?? throw PacketException.Json("invalid base-64 text");
    }

    /// <summary>
    /// Reads the bytes of base-64 text of the <paramref name="expectedLength"/>, checking the length before decoding.
    /// </summary>
    public static byte[] Bytes(ref Utf8JsonReader reader, int expectedLength)
    {
        if (reader.TokenType != JsonTokenType.String)
        {
            throw Unexpected(ref reader, "base-64 text");
        }
        ReadOnlySpan<byte> text = Utf8(ref reader);
        int length = Base64Text.DecodedLength(text);
        if (length < 0)
        {
            throw PacketException.Json("invalid base-64 text");
        }
        if (length != expectedLength)
        {
            throw PacketException.Json($"expected {expectedLength} bytes, got {length}");
        }
        return Base64Text.Decode(text)
            ?? throw PacketException.Json("invalid base-64 text");
    }

    /// <summary>
    /// Reads a value from the base-64 text of its encoding.
    /// </summary>
    /// <remarks>
    /// A field or a case the writer didn't know is the base-64 text of its encoded bytes.
    /// </remarks>
    public static T Encoded<T, TCodec>(ref Utf8JsonReader reader, int levels)
        where TCodec : ICodec<T>
    {
        return TCodec.Read(Bytes(ref reader), levels);
    }

    /// <summary>
    /// Reads the base-64 text of the bytes of a case without a value, which are none.
    /// </summary>
    public static void EncodedEmpty(ref Utf8JsonReader reader)
    {
        byte[] bytes = Bytes(ref reader);
        if (bytes.Length != 0)
        {
            throw PacketException.TooLong(0, bytes.Length);
        }
    }

    /// <summary>
    /// Reads the value of the unknown field with the <paramref name="tag"/>.
    /// </summary>
    /// <exception cref="PacketException">The field is repeated, or isn't base-64.</exception>
    public static void UnknownField(
        ref Utf8JsonReader reader, ushort tag, ref UnknownFields? unknownFields)
    {
        unknownFields ??= new UnknownFields();
        if (!unknownFields.TryAdd(tag, Bytes(ref reader)))
        {
            throw Repeated($"field `{tag}`");
        }
    }

    /// <summary>
    /// Appends the value of the unknown field with the <paramref name="tag"/> to the list for deferred sorting.
    /// </summary>
    /// <exception cref="PacketException">The value isn't base-64.</exception>
    public static void UnknownField(
        ref Utf8JsonReader reader,
        ushort tag,
        ref List<KeyValuePair<ushort, byte[]>>? unknownFields)
    {
        unknownFields ??= [];
        unknownFields.Add(new KeyValuePair<ushort, byte[]>(tag, Bytes(ref reader)));
    }

    /// <summary>
    /// Sorts the collected unknown fields and rejects any duplicate tag numbers.
    /// </summary>
    /// <exception cref="PacketException">A tag number appears more than once.</exception>
    public static UnknownFields? FinishUnknownFields(
        List<KeyValuePair<ushort, byte[]>>? unknownFields)
    {
        if (unknownFields is null || unknownFields.Count == 0)
        {
            return null;
        }
        bool isOrdered = true;
        for (int index = 1; index < unknownFields.Count; index++)
        {
            if (unknownFields[index - 1].Key >= unknownFields[index].Key)
            {
                isOrdered = false;
                break;
            }
        }
        if (!isOrdered)
        {
            unknownFields.Sort(static (x, y) => x.Key.CompareTo(y.Key));
            for (int index = 1; index < unknownFields.Count; index++)
            {
                if (unknownFields[index - 1].Key == unknownFields[index].Key)
                {
                    throw Repeated($"field `{unknownFields[index].Key}`");
                }
            }
        }
        return new UnknownFields(unknownFields);
    }

    /// <summary>
    /// Checks the object of a variant has no other case.
    /// </summary>
    public static void EndCase(ref Utf8JsonReader reader)
    {
        Value(ref reader);
        if (reader.TokenType != JsonTokenType.EndObject)
        {
            throw PacketException.Json("a variant with more than one case");
        }
    }

    /// <summary>
    /// Creates the exception of a variant without a case.
    /// </summary>
    public static PacketException NoCase()
    {
        return PacketException.Json("a variant without a case");
    }

    /// <summary>
    /// Creates the exception of a case with the unknown <paramref name="name"/>.
    /// </summary>
    public static PacketException UnknownCase(ReadOnlySpan<byte> name)
    {
        return PacketException.Json($"an unknown case `{Encoding.UTF8.GetString(name)}`");
    }

    /// <summary>
    /// Creates the exception of a repeated field, element or key.
    /// </summary>
    public static PacketException Repeated(string what)
    {
        return PacketException.Json($"a repeated {what}");
    }

    /// <summary>
    /// Creates the exception of a struct without the field with the <paramref name="name"/>.
    /// </summary>
    public static PacketException Missing(string name)
    {
        return PacketException.Json($"a missing field `{name}`");
    }

    /// <summary>
    /// Gets the float of the text of the name of a float that isn't finite.
    /// </summary>
    private static double NonFinite(ReadOnlySpan<byte> text)
    {
        if (text.SequenceEqual("NaN"u8))
        {
            return double.NaN;
        }
        else if (text.SequenceEqual("Infinity"u8))
        {
            return double.PositiveInfinity;
        }
        else if (text.SequenceEqual("-Infinity"u8))
        {
            return double.NegativeInfinity;
        }
        throw PacketException.Json("expected a number, `NaN`, `Infinity` or `-Infinity`");
    }

    /// <summary>
    /// Reads the integer of a number token, of a <c>u64</c> or an <c>i64</c>.
    /// </summary>
    /// <remarks>
    /// Rust's <c>serde_json</c> reads <c>-0</c> as a float, so it isn't an integer.
    /// </remarks>
    private static Integer NumberToken(ref Utf8JsonReader reader)
    {
        ReadOnlySpan<byte> token = reader.ValueSpan;
        if (!IsInteger(token) || !IsWithin64Bits(token) || token.SequenceEqual("-0"u8))
        {
            throw PacketException.Json("expected an integer");
        }
        return ParseInteger(token, true);
    }

    /// <summary>
    /// Checks if the <paramref name="token"/> is a string or the name of a property.
    /// </summary>
    private static bool IsText(JsonTokenType token)
    {
        return token is JsonTokenType.String or JsonTokenType.PropertyName;
    }

    /// <summary>
    /// Checks if the JSON number <paramref name="token"/> has no fraction and no exponent.
    /// </summary>
    private static bool IsInteger(ReadOnlySpan<byte> token)
    {
        return !token.ContainsAny(".eE"u8);
    }

    /// <summary>
    /// Checks if the JSON integer is within a <c>u64</c>, or an <c>i64</c> if negative.
    /// </summary>
    private static bool IsWithin64Bits(ReadOnlySpan<byte> token)
    {
        Integer integer = ParseInteger(token, true);
        return integer.IsNegative
            ? integer.Magnitude <= (UInt128)long.MaxValue + 1
            : integer.Magnitude <= ulong.MaxValue;
    }

    /// <summary>
    /// Parses the digits of an integer after an optional <c>-</c>, which needs a signed type.
    /// </summary>
    private static Integer ParseInteger(ReadOnlySpan<byte> text, bool isSigned)
    {
        bool isNegative = false;
        if (!text.IsEmpty && isSigned && text[0] == (byte)'-')
        {
            isNegative = true;
            text = text[1..];
        }
        if (text.IsEmpty)
        {
            throw PacketException.Json("expected an integer");
        }
        UInt128 magnitude = 0;
        UInt128 most = UInt128.MaxValue / 10;
        foreach (byte c in text)
        {
            if (c < (byte)'0' || c > (byte)'9' || magnitude > most)
            {
                throw PacketException.Json("expected an integer in range");
            }
            UInt128 next = magnitude * 10 + (uint)(c - '0');
            if (next < magnitude)
            {
                throw PacketException.Json("expected an integer in range");
            }
            magnitude = next;
        }
        return new Integer(isNegative, magnitude);
    }

    /// <summary>
    /// Gets the <paramref name="integer"/> from <paramref name="min"/> to <paramref name="max"/>.
    /// </summary>
    private static Int128 InRange(Integer integer, Int128 min, Int128 max)
    {
        if (!integer.IsNegative || integer.Magnitude == 0)
        {
            if (integer.Magnitude > (UInt128)max || (Int128)integer.Magnitude < min)
            {
                throw PacketException.Json("an integer is out of range");
            }
            return (Int128)integer.Magnitude;
        }
        if (min >= 0 || integer.Magnitude > (UInt128)(-(min + 1)) + 1)
        {
            throw PacketException.Json("an integer is out of range");
        }
        return integer.Magnitude == (UInt128)Int128.MaxValue + 1
            ? Int128.MinValue
            : -(Int128)integer.Magnitude;
    }

    /// <summary>
    /// An integer of a sign and a magnitude.
    /// </summary>
    private readonly record struct Integer(bool IsNegative, UInt128 Magnitude)
    {
        /// <summary>
        /// Gets the decimal text of the integer. (ex: <c>-7</c>)
        /// </summary>
        public override string ToString()
        {
            string magnitude = Magnitude.ToString(CultureInfo.InvariantCulture);
            return IsNegative && Magnitude != 0 ? $"-{magnitude}" : magnitude;
        }
    }
}
