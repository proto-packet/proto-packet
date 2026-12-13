using System;
using System.Buffers.Binary;
using System.Collections.Generic;
using System.Globalization;
using ProtoPacket.Codecs;
using ProtoPacket.Test.Numbers.Fixed;
using Xunit;
using Price = ProtoPacket.Fixed64<ProtoPacket.Codecs.Digits<ProtoPacket.Codecs.Digit1, ProtoPacket.Codecs.Digit0>, ProtoPacket.Codecs.Digit2>;
using PriceCodec = ProtoPacket.Codecs.Fixed64Codec<ProtoPacket.Codecs.Digits<ProtoPacket.Codecs.Digit1, ProtoPacket.Codecs.Digit0>, ProtoPacket.Codecs.Digit2>;
using Wide = ProtoPacket.Fixed128<ProtoPacket.Codecs.Digits<ProtoPacket.Codecs.Digit3, ProtoPacket.Codecs.Digit8>, ProtoPacket.Codecs.Digit0>;
using WideCodec = ProtoPacket.Codecs.Fixed128Codec<ProtoPacket.Codecs.Digits<ProtoPacket.Codecs.Digit3, ProtoPacket.Codecs.Digit8>, ProtoPacket.Codecs.Digit0>;

namespace ProtoPacket.Test.Tests;

/// <summary>
/// Tests the <c>fixed&lt;P, S&gt;</c> types: scaled integers, text, validation and JSON.
/// </summary>
public class FixedTests
{
    /// <summary>
    /// The largest scaled integer of 38 digits.
    /// </summary>
    private static readonly Int128 Max38 = Int128.Parse(new string('9', 38), CultureInfo.InvariantCulture);

    [Fact]
    public void Decimals()
    {
        // a decimal is a scaled integer of at most `P` digits
        Assert.Equal(9_999_999_999, Price.MaxScaled);
        Assert.Equal(Max38, Wide.MaxScaled);
        Assert.Equal(1250, Price.FromScaled(1250).Scaled);
        Assert.Equal(Price.Parse("-99999999.99"), Price.FromScaled(-9_999_999_999));
        Assert.Throws<ArgumentOutOfRangeException>(() => Price.FromScaled(10_000_000_000));
        Assert.Throws<ArgumentOutOfRangeException>(
            () => Fixed128<Digits<Digit3, Digit8>, Digits<Digit1, Digit0>>.FromScaled(Max38 + 1));
        Assert.Throws<ArgumentOutOfRangeException>(
            () => Fixed128<Digits<Digit3, Digit8>, Digits<Digit1, Digit0>>.FromScaled(-Max38 - 1));
        Assert.Equal(Price.Zero, default);
        Assert.Equal(12.5, Price.Parse("12.5").ToDouble());

        // it is ordered by number
        Assert.True(Price.Parse("-1.00") < Price.Parse("-0.99"));
        Assert.True(Price.Parse("-0.01") < Price.Parse("0"));
        Assert.True(Price.Parse("0.99") < Price.Parse("1"));

        // a precision or a scale out of range is rejected when the type is first used
        Assert.Throws<TypeInitializationException>(() => Fixed64<Digit2, Digit3>.MaxScaled);
        Assert.Throws<TypeInitializationException>(() => Fixed64<Digits<Digit1, Digit9>, Digit0>.MaxScaled);
        Assert.Throws<TypeInitializationException>(() => Fixed128<Digits<Digit1, Digit8>, Digit0>.MaxScaled);
    }

    [Fact]
    public void Text()
    {
        // the text has exactly `S` digits after the point, and one `0` before it at least
        (long Scaled, string Text)[] cases =
        [
            (0, "0.00"),
            (1250, "12.50"),
            (-5, "-0.05"),
            (-100, "-1.00"),
            (9_999_999_999, "99999999.99"),
            (-9_999_999_999, "-99999999.99"),
        ];
        foreach ((long scaled, string text) in cases)
        {
            Price value = Price.FromScaled(scaled);
            Assert.Equal(text, value.ToString());
            Assert.Equal(value, Price.Parse(text));
        }
        Assert.Equal("-12", Fixed64<Digit5, Digit0>.FromScaled(-12).ToString());
        Assert.Equal(
            "-0." + new string('9', 38),
            Fixed128<Digits<Digit3, Digit8>, Digits<Digit3, Digit8>>.FromScaled(-Max38).ToString());
        Assert.Equal(new string('9', 38), Wide.FromScaled(Max38).ToString());

        // fewer digits after the point are read too, and no rounding is done
        (string Text, long? Scaled)[] texts =
        [
            ("12", 1200),
            ("12.5", 1250),
            ("-0", 0),
            ("-0.00", 0),
            ("007.10", 710),
            ("12.505", null),
            ("100000000", null),
            ("", null),
            ("-", null),
            ("12.", null),
            (".5", null),
            ("+1", null),
            ("1e2", null),
            (" 1", null),
            ("1-", null),
            ("1.2.3", null),
        ];
        foreach ((string text, long? scaled) in texts)
        {
            long? parsed = Price.TryParse(text, out Price value) ? value.Scaled : null;
            Assert.True(scaled == parsed, text);
        }
        Assert.Throws<FormatException>(() => Fixed64<Digit5, Digit0>.Parse("1.5"));
    }

    [Fact]
    public void Encodings()
    {
        // a decimal of at most 18 digits is a little-endian `i64`, and of more an `i128`
        Assert.Equal(
            [1, 0, .. BitConverter.GetBytes(1250L)],
            new FixedCase.Small(Price.Parse("12.50")).Encode());
        byte[] large = new byte[16];
        BitConverter.TryWriteBytes(large, -10_000_000_000L);
        large.AsSpan(8).Fill(0xFF);
        Assert.Equal(
            [2, 0, .. large],
            new FixedCase.Large(Fixed128<Digits<Digit3, Digit8>, Digits<Digit1, Digit0>>.Parse("-1")).Encode());
    }

    [Fact]
    public void Validation()
    {
        // a scaled integer of more than `P` digits is rejected wherever it is
        byte[] one = BitConverter.GetBytes(100L);
        foreach (long scaled in new[] { 10_000_000_000L, -10_000_000_000L, long.MinValue })
        {
            byte[] bad = BitConverter.GetBytes(scaled);
            AssertInvalid(() => PricesRef.Create(Join(one, bad)));
            AssertInvalid(() => Packet.Decode<List<Price>, ListCodec<Price, PriceCodec>>(bad));
            AssertInvalid(() => Packet.Decode<List<Prices>, ListCodec<Prices, PricesCodec>>(Join(one, one, bad, one)));
            AssertInvalid(() => FixedCaseRef.Create(Join([1, 0], bad)));
            AssertInvalid(() => FixedCase.Decode(Join([1, 0], bad)));
        }
        foreach (Int128 scaled in new[] { Max38 + 1, -Max38 - 1, Int128.MaxValue })
        {
            byte[] bad = new byte[16];
            BinaryPrimitives.WriteInt128LittleEndian(bad, scaled);
            AssertInvalid(() => FixedCaseRef.Create(Join([2, 0], bad)));
        }

        // the fields of a struct
        byte[] bytes = Zeros().Encode();
        (int Offset, Int128 Scaled, int Size)[] cases =
        [
            (0, 1_000_000_000_000_000_000, 8),
            (8, Int128.Parse("10000000000000000000", CultureInfo.InvariantCulture), 16),
            (24, Max38 + 1, 16),
            (40, 10, 8),
        ];
        foreach ((int offset, Int128 scaled, int size) in cases)
        {
            byte[] invalid = [.. bytes];
            byte[] bad = new byte[16];
            BinaryPrimitives.WriteInt128LittleEndian(bad, scaled);
            bad.AsSpan(0, size).CopyTo(invalid.AsSpan(offset));
            AssertInvalid(() => FixedFieldsRef.Create(invalid));
            AssertInvalid(() => FixedFields.Decode(invalid));
        }
    }

    [Fact]
    public void Json()
    {
        // a decimal is its text, and it is a text key
        FixedMessage message = new FixedMessage
        {
            One = Price.Parse("-0.5"),
            Two = Wide.FromScaled(Max38),
            Three = new SortedDictionary<Price, string> { [Price.Parse("2")] = "two" },
        };
        string json = $"{{\"one\":\"-0.50\",\"two\":\"{new string('9', 38)}\",\"three\":{{\"2.00\":\"two\"}}}}";
        Assert.Equal(json, message.ToJson());
        Assert.Equal(message, FixedMessage.FromJson(json));
        Assert.Equal("\"99999999999999999999999999999999999999\"", Packet.ToJson<Wide, WideCodec>(Wide.FromScaled(Max38)));

        // shorter text and an integer are read, and a float number or more digits aren't
        Assert.Equal(Price.Parse("7.50"), Packet.FromJson<Price, PriceCodec>("\"7.5\""));
        Assert.Equal(Price.Parse("-7.00"), Packet.FromJson<Price, PriceCodec>("-7"));
        foreach (string text in new[] { "\"7.555\"", "7.5", "\"1000000000\"", "10000000000", "\"x\"" })
        {
            Assert.Throws<PacketException>(() => Packet.FromJson<Price, PriceCodec>(text));
        }
    }

    /// <summary>
    /// Asserts that the <paramref name="action"/> fails with <see cref="PacketError.InvalidFixed"/>.
    /// </summary>
    private static void AssertInvalid(Func<object> action)
    {
        Assert.Equal(PacketError.InvalidFixed, Assert.Throws<PacketException>(action).Reason);
    }

    /// <summary>
    /// Joins the <paramref name="parts"/> into one array.
    /// </summary>
    private static byte[] Join(params byte[][] parts)
    {
        List<byte> joined = [];
        foreach (byte[] part in parts)
        {
            joined.AddRange(part);
        }
        return [.. joined];
    }

    /// <summary>
    /// Creates the fields with every decimal 0 and every collection empty.
    /// </summary>
    private static FixedFields Zeros()
    {
        return new FixedFields
        {
            One = default,
            Two = default,
            Three = default,
            Four = default,
            Six = [],
            Seven = [default, default],
            Eight = SetCodec<Fixed64<Digit5, Digit0>, Fixed64Codec<Digit5, Digit0>>.Create(),
            Nine = MapCodec<Price, Fixed128<Digits<Digit2, Digit0>, Digit5>, PriceCodec, Fixed128Codec<Digits<Digit2, Digit0>, Digit5>>.Create(),
            Ten = [],
        };
    }
}
